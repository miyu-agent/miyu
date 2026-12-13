<#
桌面版 msi 的真装（施工 RL-15，.github/workflows/desktop-install-test.yml）：照用户的做法装、核、卸。只在 CI 的 Windows 机器上跑，别在自己的
电脑上跑（会新建一个本机用户、装进它的 %LOCALAPPDATA%、改它的 PATH）。

  pwsh -File packaging/test-desktop/windows.ps1 -Dir <放安装包的目录> -Version <版本> -Rows <结果表>

CI 的机器上跑步骤的账号是管理员，看不出「要不要提权」。所以这一份先新建一个只在 Users 组里的本机用户，把自己和安装包拷进一个它读得了的
目录，以它的身份（Start-Process -Credential，加载它的用户配置）再跑一遍自己（-Body）：普通用户 /qn 装、卸的时候不会弹 UAC，要提权的
地方直接失败，所以装上、卸掉就说明全程不用提权。另外看 msi 的日志里 Privileged 有没有设、Windows Installer 登记的是不是只给当前用户。

msi 只有一个（施工 RL-18）：英文是基础，简体中文、日文是内嵌的语言转换。先核摘要信息的 Template（Languages）写着 x64;1033,2052,1041、
_Storages 里有 2052、1041 两份转换。runner 的界面语言是英文、改不了，所以照用户界面语言自动挑这一条在这里测不到（留给真机），这里用
TRANSFORMS=:<LCID> 显式套用，看三种语言都装得上、套上的语言对、ProductCode 不变。

三轮：
1. zh-CN（TRANSFORMS=:2052），照默认（ADDTOPATH=1）：装在 %LOCALAPPDATA%\Programs\Miyu Desktop\、用户的 PATH 里有它；新开一个进程（照注册表重拼 PATH）跑
   miyu、miyu-tui、miyu-applet 的 --version，miyu upgrade --check --format json 的 channel 是 msi；install.toml 写 msi；开始菜单的快捷方式
   在、带托盘的应用身份；msiexec /x 卸掉以后目录、快捷方式、PATH 那一项、注册表键都没了。
   msi 日志里的 ProductLanguage 是 2052、Windows Installer 登记的转换是 :2052。
2. en-US（不套转换），ADDTOPATH=0（安装界面上那个勾选框去掉的样子）：装上、miyu.exe 报这一版、PATH 里没有它、没记 AddedToPath、
   ProductLanguage 是 1033、没登记转换；卸掉以后目录没了。
3. ja-JP（TRANSFORMS=:1041）：装上、miyu.exe 报这一版、ProductLanguage 是 1041、登记的转换是 :1041；卸掉以后目录没了。
#>
param(
    [Parameter(Mandatory = $true)][string]$Dir,
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$Rows,
    [switch]$Body
)

$ErrorActionPreference = 'Stop'

# 托盘的应用身份：托盘 src/toast.rs 的 APP_ID，即 tauri.conf.json 的 identifier；开始菜单的快捷方式带它，通知才认得出是谁。
$AppId = 'io.github.miyu-agent.miyu-applet'

function Row([string]$mark, [string]$item, [string]$note = '') {
    $note = ($note -replace "[`r`n`t]+", ' ').Trim()
    if ($note.Length -gt 300) { $note = $note.Substring(0, 300) }
    Add-Content -Encoding utf8 -LiteralPath $Rows -Value "$mark`t$item`t$note"
    Write-Host "$mark $item　$note"
}
function Judge([bool]$ok, [string]$item, [string]$note = '') {
    Row ($(if ($ok) { '✓' } else { '✗' })) $item $note
}

if (-not $Body) {
    # 以普通用户的身份再跑一遍自己。
    $work = 'C:\miyu-desktop-test'
    New-Item -ItemType Directory -Force $work | Out-Null
    Copy-Item -LiteralPath $PSCommandPath (Join-Path $work 'windows.ps1')
    Copy-Item (Join-Path $Dir '*.msi') $work
    $name = 'miyu-desktop-test'
    # 不超过 14 个字符：长了 net user 要问一句「Windows 2000 以前的系统用不了，要继续吗」，没人答就失败。
    $password = 'Mi1!' + [guid]::NewGuid().ToString('N').Substring(0, 10)
    & net user $name $password /add /expires:never | Out-Null
    if ($LASTEXITCODE -ne 0) { Row '✗' '新建普通用户' "net user 退出码 $LASTEXITCODE"; exit 1 }
    & icacls $work /grant "${name}:(OI)(CI)M" | Out-Null
    $groups = (& net user $name | Out-String)
    Row '—' '新建普通用户' "$name（$((($groups -split "`n") | Where-Object { $_ -match '\*' }) -join ' ')）"
    # Windows Server 上 DisableMSI 没设的当 1：不是管理员的不许装没下发的 msi（1625「被系统策略禁止」）；Windows 10、11 当 0，普通用户
    # 照样装（Windows Installer 团队的说明）。照桌面系统的默认写成 0，记一行。
    $policy = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\Installer'
    New-Item -Force $policy | Out-Null
    New-ItemProperty -Force -Path $policy -Name DisableMSI -PropertyType DWord -Value 0 | Out-Null
    Row '—' 'DisableMSI 照 Windows 10、11 的默认写成 0' 'Windows Server 没设的当 1，普通用户装 msi 报 1625'
    $secure = ConvertTo-SecureString $password -AsPlainText -Force
    $credential = [pscredential]::new("$env:COMPUTERNAME\$name", $secure)
    $inner = Join-Path $work 'rows.tsv'
    $arguments = @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $work 'windows.ps1'),
        '-Body', '-Dir', $work, '-Version', $Version, '-Rows', $inner)
    $out = Join-Path $work 'out.txt'
    $err = Join-Path $work 'err.txt'
    $run = Start-Process (Get-Command pwsh).Source -Credential $credential -LoadUserProfile -WorkingDirectory $work `
        -ArgumentList $arguments -RedirectStandardOutput $out -RedirectStandardError $err -Wait -PassThru
    Get-Content -Encoding utf8 $out, $err -ErrorAction SilentlyContinue | Write-Host
    if (Test-Path $inner) { Get-Content -Encoding utf8 $inner | Add-Content -Encoding utf8 -LiteralPath $Rows }
    Judge ($run.ExitCode -eq 0) '以普通用户的身份跑完' "退出码 $($run.ExitCode)"
    foreach ($log in Get-ChildItem $work -Filter '*.log') {
        Write-Host "── $($log.Name) 里的错误 ──"
        Select-String -LiteralPath $log.FullName -Pattern 'Return value 3|Error \d{4}|error code|Note: 1: 1708|MainEngineThread is returning|policy value .(DisableMsi|DisableUserInstalls|AlwaysInstallElevated)' |
            Select-Object -First 20 |
            ForEach-Object { Write-Host $_.Line }
    }
    exit $run.ExitCode
}

# ── 以下以普通用户的身份跑：一项不过接着看下一项，结果都记在结果表里 ──
$ErrorActionPreference = 'Continue'
$me = [Security.Principal.WindowsIdentity]::GetCurrent()
$admin = ([Security.Principal.WindowsPrincipal]$me).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
Judge (-not $admin) '以普通用户的身份装（不是管理员）' $me.Name

# Start-Process -Credential 换了身份，环境变量却是照拷管理员的（%LOCALAPPDATA%、%TEMP% 指着 runneradmin 的目录，msiexec 写不进
# 临时目录就报 1619）。照这个用户在 ProfileList 里登记的用户目录改回来，同新登录的人一样。
$UserHome = (Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\$($me.User.Value)").ProfileImagePath
$env:USERPROFILE = $UserHome
$env:HOMEDRIVE = Split-Path -Qualifier $UserHome
$env:HOMEPATH = Split-Path -NoQualifier $UserHome
$env:USERNAME = $me.Name.Split('\')[-1]
$env:APPDATA = Join-Path $UserHome 'AppData\Roaming'
$env:LOCALAPPDATA = Join-Path $UserHome 'AppData\Local'
$env:TEMP = $env:TMP = Join-Path $env:LOCALAPPDATA 'Temp'
New-Item -ItemType Directory -Force $env:TEMP | Out-Null
Row '—' '这个用户的目录、注册表' "$UserHome，HKCU 是 HKEY_USERS\$($me.User.Value)：$(Test-Path "Registry::HKEY_USERS\$($me.User.Value)")"

$Install = Join-Path $env:LOCALAPPDATA 'Programs\Miyu Desktop'
$Shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Miyu\Miyu.lnk'
$DesktopShortcut = Join-Path $UserHome 'Desktop\Miyu.lnk'
$Key = 'HKCU:\Software\miyu-agent\Miyu Desktop'
$Msiexec = Join-Path $env:SystemRoot 'System32\msiexec.exe'

function Invoke-Msi([string[]]$arguments, [string]$log) {
    $run = Start-Process $Msiexec -ArgumentList ($arguments + @('/qn', '/l*v', "`"$log`"")) -Wait -PassThru
    return $run.ExitCode
}

# 用户的 PATH 里有没有安装目录（照注册表，比较时去掉末尾的反斜杠、不分大小写）。
function Test-UserPath {
    $value = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (-not $value) { return $false }
    $want = $Install.TrimEnd('\')
    return [bool]($value -split ';' | Where-Object { $_.TrimEnd('\') -ieq $want })
}

# 新开一个进程看：PATH 照注册表重拼（同新开一个终端），找 miyu、miyu-tui、miyu-applet，跑它们的 --version 和 miyu upgrade --check。
function Invoke-FreshShell {
    $saved = $env:Path
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    try {
        return & (Get-Command pwsh).Source -NoProfile -NonInteractive -Command {
            $found = @{}
            foreach ($name in 'miyu', 'miyu-tui', 'miyu-applet') {
                $command = Get-Command $name -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
                $found[$name] = if ($command) { $command.Source } else { '' }
            }
            $said = @{}
            if ($found['miyu']) {
                $said['miyu'] = [string](& $found['miyu'] --version 2>&1)
                $said['check'] = [string]((& $found['miyu'] upgrade --check --format json 2>&1) -join "`n")
            }
            if ($found['miyu-tui']) { $said['miyu-tui'] = [string](& $found['miyu-tui'] --version 2>&1) }
            if ($found['miyu-applet']) {
                # 托盘是窗口程序：照它的标准输出等它退出。
                $file = [IO.Path]::GetTempFileName()
                Start-Process $found['miyu-applet'] -ArgumentList '--version' -RedirectStandardOutput $file -NoNewWindow -Wait
                $said['miyu-applet'] = (Get-Content -Raw $file).Trim()
            }
            return @{ Found = $found; Said = $said }
        }
    } finally {
        $env:Path = $saved
    }
}

# WindowsInstaller.Installer 没有给 PowerShell 的类型信息，方法、属性都照名字调。
$Installer = New-Object -ComObject WindowsInstaller.Installer
# 参数先去掉 PowerShell 包的那一层：PSObject 交给 COM 报 DISP_E_TYPEMISMATCH。
function Invoke-Com($target, [string]$kind, [string]$name, [object[]]$arguments = @()) {
    $plain = [object[]]::new($arguments.Count)
    for ($i = 0; $i -lt $arguments.Count; $i++) {
        $plain[$i] = if ($null -eq $arguments[$i]) { $null } else { $arguments[$i].psobject.BaseObject }
    }
    return $target.GetType().InvokeMember($name, $kind, $null, $target, $plain)
}

# Windows Installer 登记的 Miyu：编号、装法（AssignmentType 0 是只给当前用户，1 是给这台电脑）、登记的语言和套过的转换。登记的语言
# 照摘要信息 Template 里的第一种（Windows Installer 团队的说明），一个 msi 三种语言的都是 1033，所以只记不判。
function Get-Product {
    $list = Invoke-Com $Installer 'GetProperty' 'Products'
    foreach ($code in $list) {
        $name = Invoke-Com $Installer 'GetProperty' 'ProductInfo' @($code, 'ProductName')
        if ($name -eq 'Miyu') {
            return @{
                Code = $code
                Assignment = Invoke-Com $Installer 'GetProperty' 'ProductInfo' @($code, 'AssignmentType')
                Language = [string](Invoke-Com $Installer 'GetProperty' 'ProductInfo' @($code, 'Language'))
                Transforms = [string](Invoke-Com $Installer 'GetProperty' 'ProductInfo' @($code, 'Transforms'))
            }
        }
    }
    return $null
}

# 只读打开 msi，读摘要信息的 Template、_Storages 里的名字、ProductCode；读完放掉，不占着文件。
function Read-Msi([string]$path) {
    $database = Invoke-Com $Installer 'InvokeMethod' 'OpenDatabase' @($path, 0)
    $summary = Invoke-Com $database 'GetProperty' 'SummaryInformation' @(0)
    $template = [string](Invoke-Com $summary 'GetProperty' 'Property' @(7))
    $read = {
        param([string]$sql)
        $view = Invoke-Com $database 'InvokeMethod' 'OpenView' @($sql)
        [void](Invoke-Com $view 'InvokeMethod' 'Execute')
        $values = @()
        while ($record = Invoke-Com $view 'InvokeMethod' 'Fetch') {
            $values += [string](Invoke-Com $record 'GetProperty' 'StringData' @(1))
            [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($record)
        }
        [void](Invoke-Com $view 'InvokeMethod' 'Close')
        [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($view)
        return , $values
    }
    $storages = & $read 'SELECT `Name` FROM `_Storages`'
    $code = (& $read "SELECT ``Value`` FROM ``Property`` WHERE ``Property`` = 'ProductCode'") -join ''
    foreach ($target in $summary, $database) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($target) }
    return @{ Template = $template; Storages = @($storages | Sort-Object); Code = $code }
}

# 快捷方式带的应用身份：先照属性系统读（Shell.Application 的 ExtendedProperty），读不到的看 .lnk 里存的属性有没有这一串。
function Get-ShortcutAppId([string]$path) {
    $shell = New-Object -ComObject Shell.Application
    $item = $shell.NameSpace((Split-Path $path)).ParseName((Split-Path $path -Leaf))
    $id = [string]$item.ExtendedProperty('System.AppUserModel.ID')
    if ($id) { return "$id（属性系统）" }
    # 存的是 UTF-16：从第 0、第 1 个字节起各解一遍，不管它在奇数还是偶数位置上都找得到。
    $bytes = [IO.File]::ReadAllBytes($path)
    foreach ($start in 0, 1) {
        if ([Text.Encoding]::Unicode.GetString($bytes, $start, $bytes.Length - $start).Contains($AppId)) { return "$AppId（.lnk 里存的属性）" }
    }
    return ''
}

# msi 日志里提权的痕迹：Privileged 设了就是以提升的权限装的。
function Test-Unprivileged([string]$log) {
    $text = Get-Content -Raw $log
    $privileged = $text -match 'Property\([SC]\): Privileged = 1'
    $all = [regex]::Match($text, 'Property\(S\): ALLUSERS = (.*)').Groups[1].Value.Trim()
    return @{ Ok = -not $privileged; Note = "Privileged $(if ($privileged) { '= 1' } else { '没有设' })，ALLUSERS $(if ($all) { "= $all" } else { '没有设（只给当前用户）' })" }
}

# PowerShell 的变量名不分大小写：别叫 $version，会盖掉参数 $Version。
$versionLine = "miyu $Version"
$msi = Join-Path $Dir "miyu-agent-desktop-$Version-windows-x86_64.msi"

# ── 安装包本身：摘要信息写了三种语言，两份语言转换内嵌着 ──
$Languages = 'x64;1033,2052,1041'
$package = Read-Msi $msi
Judge ($package.Template -eq $Languages) "摘要信息的 Template（Languages）是 $Languages" $package.Template
Judge (($package.Storages -join ',') -eq '1041,2052') '_Storages 里内嵌着语言转换 2052、1041' ($package.Storages -join ', ')
Row '—' '基础的 ProductCode' $package.Code

# 装的时候套没套上转换：msi 日志最后列出的 ProductLanguage 是那个 LCID，Windows Installer 登记的转换是 :<LCID>（不套的没有）；ProductCode
# 不变（语言转换只换界面的字和语言）。
function Test-Language([string]$label, [string]$lcid, [string]$log) {
    $said = [regex]::Match((Get-Content -Raw $log), 'Property\(S\): ProductLanguage = (\d+)').Groups[1].Value
    Judge ($said -eq $lcid) "${label}：装的时候 ProductLanguage 是 $lcid（msi 日志）" "$(if ($said) { $said } else { '日志里没有' })"
    $product = Get-Product
    $transforms = if ($product) { $product.Transforms } else { '没登记' }
    $right = if ($lcid -eq '1033') { -not $transforms } else { $transforms -match ":$lcid(;|$)" }
    Judge ($product -and $right) "${label}：Windows Installer 登记的转换是 $(if ($lcid -eq '1033') { '空的' } else { ":$lcid" })" "$(if ($transforms) { $transforms } else { '空的' })"
    Row '—' "${label}：Windows Installer 登记的语言" "$(if ($product) { $product.Language } else { '没登记' })（照 Template 的第一种）"
    Judge ($product -and $product.Code -eq $package.Code) "${label}：ProductCode 和安装包的一样" "$(if ($product) { $product.Code } else { '没登记' })"
}

# ── 第一轮：zh-CN（TRANSFORMS=:2052），照默认 ──
$log = Join-Path $Dir 'zh-CN-install.log'
$code = Invoke-Msi @('/i', "`"$msi`"", 'TRANSFORMS=:2052') $log
Judge ($code -eq 0) 'zh-CN：msiexec /i TRANSFORMS=:2052 /qn 装上' "退出码 $code"
Test-Language 'zh-CN' '2052' $log
$quiet = Test-Unprivileged $log
Judge $quiet.Ok 'zh-CN：装的时候没提权' $quiet.Note
Judge (Test-Path (Join-Path $Install 'miyu.exe')) 'zh-CN：装在 %LOCALAPPDATA%\Programs\Miyu Desktop\' $Install
Judge (-not (Test-Path (Join-Path $env:ProgramFiles 'Miyu Desktop'))) 'zh-CN：没装进 Program Files' (Join-Path $env:ProgramFiles 'Miyu Desktop')
$product = Get-Product
Judge ($product -and $product.Assignment -eq 0) 'zh-CN：Windows Installer 登记成只给当前用户' "$(if ($product) { "$($product.Code)，AssignmentType $($product.Assignment)" } else { '没登记' })"
Judge (Test-UserPath) 'zh-CN：用户的 PATH（HKCU\Environment）里有安装目录' ([Environment]::GetEnvironmentVariable('Path', 'User'))

$tuiVersion = ''
$tuiManifest = Join-Path $Install 'resources\packages\tui\package.toml'
if ((Test-Path $tuiManifest) -and ((Get-Content -Raw $tuiManifest) -match '(?m)^version\s*=\s*"([^"]+)"')) {
    $tuiVersion = $Matches[1]
}
$fresh = Invoke-FreshShell
foreach ($name in 'miyu', 'miyu-tui', 'miyu-applet') {
    $source = [string]$fresh.Found[$name]
    $said = [string]$fresh.Said[$name]
    $inside = $source -and $source.StartsWith($Install, [StringComparison]::OrdinalIgnoreCase)
    $right = switch ($name) {
        'miyu' { $said -eq $versionLine }
        'miyu-tui' { $tuiVersion -and $said.Contains($tuiVersion) }
        'miyu-applet' { $said -match '^miyu-applet [0-9]' }
    }
    Judge ($inside -and $right) "zh-CN：新开的进程照 PATH 找到 $name、--version 是这一版" "$source → $said"
}
$toml = Join-Path $Install 'install.toml'
Judge ((Test-Path $toml) -and (Select-String -Quiet -LiteralPath $toml -Pattern '^channel = "msi"$')) 'zh-CN：install.toml 写 channel = "msi"' "$(if (Test-Path $toml) { (Get-Content -Raw $toml) } else { '没有' })"
$check = [string]$fresh.Said['check']
$channel = $null
try { $channel = ($check.Trim() -split "`n")[-1] | ConvertFrom-Json } catch { }
Judge ($channel -and $channel.channel -eq 'msi' -and $channel.current -eq $Version) 'zh-CN：miyu upgrade --check --format json 的 channel 是 msi' $check

Judge (Test-Path $Shortcut) 'zh-CN：开始菜单的快捷方式在' $Shortcut
$id = if (Test-Path $Shortcut) { Get-ShortcutAppId $Shortcut } else { '' }
Judge ($id.StartsWith($AppId)) "zh-CN：快捷方式带托盘的应用身份 $AppId" $id
Row '—' 'zh-CN：桌面的快捷方式' "$(if (Test-Path $DesktopShortcut) { "在（$DesktopShortcut）" } else { '没有' })"

$log = Join-Path $Dir 'zh-CN-uninstall.log'
$code = Invoke-Msi @('/x', "`"$msi`"") $log
Judge ($code -eq 0) 'zh-CN：msiexec /x /qn 卸掉' "退出码 $code"
$quiet = Test-Unprivileged $log
Judge $quiet.Ok 'zh-CN：卸的时候没提权' $quiet.Note
$left = if (Test-Path $Install) { (Get-ChildItem -Recurse -Force $Install | Select-Object -First 5 | ForEach-Object FullName) -join ', ' } else { '' }
Judge (-not (Test-Path $Install)) 'zh-CN：卸掉以后安装目录没了' $left
Judge (-not (Test-Path $Shortcut) -and -not (Test-Path (Split-Path $Shortcut))) 'zh-CN：卸掉以后开始菜单的快捷方式没了' (Split-Path $Shortcut)
Judge (-not (Test-Path $DesktopShortcut)) 'zh-CN：卸掉以后桌面的快捷方式没了' $DesktopShortcut
Judge (-not (Test-UserPath)) 'zh-CN：卸掉以后 PATH 里那一项没了' ([Environment]::GetEnvironmentVariable('Path', 'User'))
Judge (-not (Test-Path $Key)) 'zh-CN：卸掉以后 HKCU\Software\miyu-agent\Miyu Desktop 没了' $Key
Judge (-not (Get-Product)) 'zh-CN：卸掉以后 Windows Installer 不再登记' ''

# ── 第二轮：en-US（不套转换），不加 PATH ──
$log = Join-Path $Dir 'en-US-install.log'
$code = Invoke-Msi @('/i', "`"$msi`"", 'ADDTOPATH=0') $log
Judge ($code -eq 0) 'en-US：msiexec /i /qn ADDTOPATH=0 装上' "退出码 $code"
Test-Language 'en-US' '1033' $log
$quiet = Test-Unprivileged $log
Judge $quiet.Ok 'en-US：装的时候没提权' $quiet.Note
$exe = Join-Path $Install 'miyu.exe'
$said = if (Test-Path $exe) { [string](& $exe --version 2>&1) } else { '没有 miyu.exe' }
Judge ($said -eq $versionLine) 'en-US：装在同一个目录、miyu.exe --version 是这一版' "$exe → $said"
Judge (-not (Test-UserPath)) 'en-US：ADDTOPATH=0 的不加 PATH' ([Environment]::GetEnvironmentVariable('Path', 'User'))
$added = (Get-ItemProperty -LiteralPath $Key -ErrorAction SilentlyContinue).AddedToPath
Judge (-not $added) 'en-US：ADDTOPATH=0 的没记 AddedToPath' "$(if ($added) { "AddedToPath = $added" } else { '没有' })"
$fresh = Invoke-FreshShell
Judge (-not ([string]$fresh.Found['miyu']).StartsWith($Install, [StringComparison]::OrdinalIgnoreCase)) 'en-US：新开的进程照 PATH 找不到装的 miyu' "$(if ($fresh.Found['miyu']) { $fresh.Found['miyu'] } else { '找不到' })"
$log = Join-Path $Dir 'en-US-uninstall.log'
$code = Invoke-Msi @('/x', "`"$msi`"") $log
Judge ($code -eq 0) 'en-US：msiexec /x /qn 卸掉' "退出码 $code"
Judge (-not (Test-Path $Install)) 'en-US：卸掉以后安装目录没了' $Install
Judge (-not (Test-Path $Shortcut)) 'en-US：卸掉以后开始菜单的快捷方式没了' $Shortcut

# ── 第三轮：ja-JP（TRANSFORMS=:1041） ──
$log = Join-Path $Dir 'ja-JP-install.log'
$code = Invoke-Msi @('/i', "`"$msi`"", 'TRANSFORMS=:1041') $log
Judge ($code -eq 0) 'ja-JP：msiexec /i TRANSFORMS=:1041 /qn 装上' "退出码 $code"
Test-Language 'ja-JP' '1041' $log
$said = if (Test-Path $exe) { [string](& $exe --version 2>&1) } else { '没有 miyu.exe' }
Judge ($said -eq $versionLine) 'ja-JP：miyu.exe --version 是这一版' "$exe → $said"
$log = Join-Path $Dir 'ja-JP-uninstall.log'
$code = Invoke-Msi @('/x', "`"$msi`"") $log
Judge ($code -eq 0) 'ja-JP：msiexec /x /qn 卸掉' "退出码 $code"
Judge (-not (Test-Path $Install)) 'ja-JP：卸掉以后安装目录没了' $Install
Judge (-not (Get-Product)) 'ja-JP：卸掉以后 Windows Installer 不再登记' ''

exit 0
