<#
桌面版的三种语言并进一个 msi（施工 RL-18，.github/workflows/installers.yml 在 Tauri 的打包工具打完以后调它）。

  pwsh -File packaging/windows/msi-languages.ps1 -Bundle <Tauri 打出来的 bundle\msi 目录> -Out <并好的 msi>

Tauri 的打包工具照 windows.json 的 wix.language 一种语言打一个 msi（candle 跑一遍，light 每种语言跑一遍，所以三份的表除了界面的字、
ProductLanguage、数据库代码页和 ProductCode 都一样）。这里照 Windows Installer 的通行做法并成一个：
1. en-US 那一份当基础，摘要信息的 Template 先写成 `x64;1033`。
2. zh-CN、ja-JP 各拷一份，ProductCode 改成基础的（Product Id="*" 在 light 时生成，三份各不相同；语言转换不该换 ProductCode），Template 写成
   `x64;<LCID>`（Tauri 的模板写 Languages="0"，三份都是 `x64;0`；torch 照两边 Template 里的语言写转换里的 ProductLanguage，Property 表里
   那一行它不比，所以不先写上，套了转换 ProductLanguage 还是 1033），用 Tauri
   带的 WiX 3 的 torch（%LOCALAPPDATA%\tauri\WixTools314\torch.exe，打包时它自己下载解开的那一份）`-t language` 和基础比出语言转换 .mst。
3. 两份转换照 WiSubStg.vbs 的做法写进基础的 _Storages，名字是 LCID（2052、1041）；摘要信息的 Template 照 WiLangId.vbs 写成
   `x64;1033,2052,1041`。用户双击时 msiexec 照用户的界面语言在这张表里找，找到同名的内嵌转换就自动套上；`TRANSFORMS=:2052` 显式套用。
   两个 vbs 是 Windows SDK 的示例，runner 上不保证有；它们调的是 WindowsInstaller.Installer 这个 COM 对象，这里直接调。
4. 自查：基础的拷贝照每份转换自己的出错条件套上，ProductCode 不变、ProductLanguage 是那个 LCID、Control 表的字和那一种语言的 msi
   一字不差（读回来的字对得上，说明代码页也换对了）；再读回并好的 msi 的 Template 和 _Storages。
#>
param(
    [Parameter(Mandatory = $true)][string]$Bundle,
    [Parameter(Mandatory = $true)][string]$Out
)

$ErrorActionPreference = 'Stop'

$Base = 'en-US'
$BaseLcid = 1033
$Transforms = [ordered]@{ 'zh-CN' = 2052; 'ja-JP' = 1041 }
$Template = 'x64;1033,2052,1041'
$Torch = Join-Path $env:LOCALAPPDATA 'tauri\WixTools314\torch.exe'

# WindowsInstaller.Installer 没有给 PowerShell 的类型信息，方法、属性都照名字调。参数先去掉 PowerShell 包的那一层（管道里来的数是
# PSObject，COM 认不出，报 DISP_E_TYPEMISMATCH）。
$Installer = New-Object -ComObject WindowsInstaller.Installer
function Get-Plain([object[]]$arguments) {
    $plain = [object[]]::new($arguments.Count)
    for ($i = 0; $i -lt $arguments.Count; $i++) {
        $plain[$i] = if ($null -eq $arguments[$i]) { $null } else { $arguments[$i].psobject.BaseObject }
    }
    return , $plain
}
function Invoke-Com($target, [string]$name, [object[]]$arguments = @()) {
    return $target.GetType().InvokeMember($name, 'InvokeMethod', $null, $target, (Get-Plain $arguments))
}
function Get-Com($target, [string]$name, [object[]]$arguments = @()) {
    return $target.GetType().InvokeMember($name, 'GetProperty', $null, $target, (Get-Plain $arguments))
}
function Set-Com($target, [string]$name, [object[]]$arguments) {
    [void]$target.GetType().InvokeMember($name, 'SetProperty', $null, $target, (Get-Plain $arguments))
}
# 数据库、视图不放掉就一直占着文件，torch、下一步打不开。
function Close-Com {
    foreach ($target in $args) {
        if ($null -ne $target) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($target) }
    }
}

# 打开方式：0 只读，1 改了要 Commit。
function Open-Msi([string]$path, [int]$mode) { return Invoke-Com $Installer 'OpenDatabase' @($path, $mode) }

# 摘要信息的 Template（PID 7，`<平台>;<语言,…>`）。
function Read-Template($database) {
    $summary = Get-Com $database 'SummaryInformation' @(0)
    $value = [string](Get-Com $summary 'Property' @(7))
    Close-Com $summary
    return $value
}
# 把 Template 的语言换成 $languages，平台照原样；在打开着、改了要 Commit 的数据库上改。
function Write-Template($database, [string]$languages) {
    $platform = (Read-Template $database).Split(';')[0]
    $summary = Get-Com $database 'SummaryInformation' @(1)
    Set-Com $summary 'Property' @(7, "$platform;$languages")
    [void](Invoke-Com $summary 'Persist')
    Close-Com $summary
}

# 跑一句 SQL，交回每一行的前 $columns 列。
function Read-Rows($database, [string]$sql, [int]$columns) {
    $view = Invoke-Com $database 'OpenView' @($sql)
    [void](Invoke-Com $view 'Execute')
    $rows = [Collections.Generic.List[object]]::new()
    while ($record = Invoke-Com $view 'Fetch') {
        $row = [string[]]::new($columns)
        for ($column = 1; $column -le $columns; $column++) { $row[$column - 1] = [string](Get-Com $record 'StringData' @($column)) }
        $rows.Add($row)
        Close-Com $record
    }
    [void](Invoke-Com $view 'Close')
    Close-Com $view
    return , $rows
}
function Read-Property($database, [string]$name) {
    $rows = Read-Rows $database "SELECT ``Value`` FROM ``Property`` WHERE ``Property`` = '$name'" 1
    if ($rows.Count -ne 1) { throw "Property 表里没有 $name" }
    return $rows[0][0]
}
function Invoke-Sql($database, [string]$sql, $record = $null) {
    $view = Invoke-Com $database 'OpenView' @($sql)
    if ($null -ne $record) { [void](Invoke-Com $view 'Execute' @($record)) } else { [void](Invoke-Com $view 'Execute') }
    [void](Invoke-Com $view 'Close')
    Close-Com $view
}
# Control 表里每个控件的字：对话框.控件 → 字。
function Read-Texts($database) {
    $texts = @{}
    foreach ($row in (Read-Rows $database 'SELECT `Dialog_`, `Control`, `Text` FROM `Control`' 3)) { $texts["$($row[0]).$($row[1])"] = $row[2] }
    return $texts
}

function Find-Msi([string]$language) {
    $found = @(Get-ChildItem -LiteralPath $Bundle -Filter "*_$language.msi")
    if ($found.Count -ne 1) { throw "$language 该有一个 msi，有 $($found.Count) 个：$($found.Name -join ' ')" }
    return $found[0].FullName
}

if (-not (Test-Path -LiteralPath $Torch)) { throw "没有 $Torch（Tauri 的打包工具打 msi 时会下载 WiX 3.14 解到这里）" }
$work = Join-Path ([IO.Path]::GetTempPath()) "msi-languages-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory -Force $work | Out-Null
New-Item -ItemType Directory -Force (Split-Path -Parent ([IO.Path]::GetFullPath($Out))) | Out-Null
$Out = [IO.Path]::GetFullPath($Out)

# 1. 基础
Copy-Item -LiteralPath (Find-Msi $Base) $Out -Force
$database = Open-Msi $Out 1
$productCode = Read-Property $database 'ProductCode'
$was = Read-Template $database
Write-Template $database ([string]$BaseLcid)
$now = Read-Template $database
[void](Invoke-Com $database 'Commit')
Close-Com $database
Write-Output "基础 $Base：ProductCode $productCode，Template $was 改成 $now"

# 2. 两份语言转换
$made = [ordered]@{}
foreach ($language in $Transforms.Keys) {
    $lcid = $Transforms[$language]
    $copy = Join-Path $work "$language.msi"
    Copy-Item -LiteralPath (Find-Msi $language) $copy
    $database = Open-Msi $copy 1
    $own = Read-Property $database 'ProductCode'
    Invoke-Sql $database "UPDATE ``Property`` SET ``Value`` = '$productCode' WHERE ``Property`` = 'ProductCode'"
    Write-Template $database ([string]$lcid)
    $now = Read-Template $database
    [void](Invoke-Com $database 'Commit')
    Close-Com $database
    $mst = Join-Path $work "$lcid.mst"
    & $Torch -nologo -p -t language $Out $copy -out $mst
    if ($LASTEXITCODE -ne 0) { throw "torch 比 $language 退出码 $LASTEXITCODE" }
    $made[$language] = @{ Lcid = $lcid; Msi = $copy; Mst = $mst }
    Write-Output "$language：ProductCode $own 改成基础的，Template 改成 $now，转换 $lcid.mst $((Get-Item $mst).Length) 字节"
}

# 3. 自查转换：照 msiexec 的样子用转换自己摘要信息里的出错条件（PID_CHARCOUNT 低 16 位）套到基础的拷贝上。不对的都记下，最后一起报。
$database = Open-Msi $Out 0
$baseTexts = Read-Texts $database
Close-Com $database
$problems = [Collections.Generic.List[string]]::new()
foreach ($language in $made.Keys) {
    $one = $made[$language]
    $summary = Get-Com $Installer 'SummaryInformation' @($one.Mst, 0)
    $flags = [int](Get-Com $summary 'Property' @(16))
    Close-Com $summary
    $probe = Join-Path $work "probe-$($one.Lcid).msi"
    Copy-Item -LiteralPath $Out $probe
    $database = Open-Msi $probe 1
    [void](Invoke-Com $database 'ApplyTransform' @($one.Mst, ($flags -band 0xFFFF)))
    $code = Read-Property $database 'ProductCode'
    $productLanguage = Read-Property $database 'ProductLanguage'
    $applied = Read-Texts $database
    Close-Com $database
    $reference = Open-Msi $one.Msi 0
    $wanted = Read-Texts $reference
    Close-Com $reference
    if ($code -ne $productCode) { $problems.Add("套上 $language 的转换以后 ProductCode 变成了 $code") }
    if ($productLanguage -ne [string]$one.Lcid) { $problems.Add("套上 $language 的转换以后 ProductLanguage 是 $productLanguage") }
    $differ = @($wanted.Keys | Where-Object { $applied[$_] -cne $wanted[$_] } | Sort-Object)
    if ($differ.Count -gt 0 -or $applied.Count -ne $wanted.Count) {
        $sample = $differ | Select-Object -First 3 | ForEach-Object { "$_ 是「$($applied[$_])」，该是「$($wanted[$_])」" }
        $problems.Add("套上 $language 的转换以后 Control 表和 $language 的 msi 有 $($differ.Count) 处不一样（$($applied.Count) 对 $($wanted.Count) 行）：$($sample -join '；')")
    }
    $changed = @($wanted.Keys | Where-Object { $baseTexts[$_] -cne $wanted[$_] } | Sort-Object)
    if ($changed.Count -eq 0) { $problems.Add("$language 的 msi 的 Control 表和 $Base 一样，转换没换字") }
    $shown = if ($changed.Count) { "，例如 $($changed[0])「$($applied[$changed[0]])」" } else { '' }
    Write-Output "$language：转换出错条件 0x$(($flags -band 0xFFFF).ToString('x'))、校验 0x$(($flags -shr 16).ToString('x'))；套上以后 ProductCode $code、ProductLanguage $productLanguage，Control 表 $($applied.Count) 行，换了字的 $($changed.Count) 行$shown"
}
if ($problems.Count) { throw ($problems -join "`n") }

# 4. 写进基础：_Storages 照 WiSubStg.vbs，Template 照 WiLangId.vbs。
$database = Open-Msi $Out 1
foreach ($language in $made.Keys) {
    $one = $made[$language]
    $view = Invoke-Com $database 'OpenView' @('SELECT `Name`, `Data` FROM `_Storages`')
    [void](Invoke-Com $view 'Execute')
    $record = Invoke-Com $Installer 'CreateRecord' @(2)
    Set-Com $record 'StringData' @(1, [string]$one.Lcid)
    [void](Invoke-Com $record 'SetStream' @(2, $one.Mst))
    # 3 是 msiViewModifyAssign：有就换、没有就加。
    [void](Invoke-Com $view 'Modify' @(3, $record))
    [void](Invoke-Com $view 'Close')
    Close-Com $record $view
}
Write-Template $database ($Template.Split(';')[1])
[void](Invoke-Com $database 'Commit')
Close-Com $database

# 5. 读回来核对。
$database = Open-Msi $Out 0
$said = Read-Template $database
$storages = @((Read-Rows $database 'SELECT `Name` FROM `_Storages`' 1) | ForEach-Object { $_[0] } | Sort-Object)
Close-Com $database
if ($said -ne $Template) { throw "摘要信息的 Template 是 $said，不是 $Template" }
$want = @($made.Values | ForEach-Object { [string]$_.Lcid } | Sort-Object)
if (($storages -join ',') -ne ($want -join ',')) { throw "_Storages 里是 $($storages -join ',')，该是 $($want -join ',')" }
Write-Output "并好了 $Out：Template $said，内嵌转换 $($storages -join '、')，$((Get-Item $Out).Length) 字节"
Remove-Item -Recurse -Force $work
