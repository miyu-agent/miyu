<#
Miyu 的安装脚本，Windows 用（施工 RL-3，设计 59 第三节第 2 条、第四节）。Linux、macOS 用 install.sh。

  & ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows)))
  & ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows))) -Prerelease       # 也算预发布
  & ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows))) -Version 2026.12.0    # 装指定的一版
  & ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows))) -Core             # 只装核心（施工 RL-11）
  & ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows))) -Uninstall        # 卸

装的是终端版（核心加终端界面，打包施工单 v2 第一节）；要网页、托盘的到官网下载桌面版的 msi。-Home 照样认（同 install.sh 的
--home），Windows 上这个脚本本来就装在用户目录。用 msi 装的桌面版在 %LOCALAPPDATA%\Programs\Miyu Desktop，这个脚本不碰它，只说一句两份各带一份核心。

从 GitHub Releases 下载 Windows 的压缩包。先用写在这里的发版公钥核 SHA256SUMS 的签名：要 PATH 上有认 Ed25519 的 openssl（Git for
Windows 带的就行），Windows 自带的工具不认。再核压缩包的 SHA-256，解开后跑一次新的 `miyu --version`。都对了才装：
  - 压缩包第一层整个放进 %LOCALAPPDATA%\Programs\Miyu\releases\<版本>\，current 是指向它的目录联接，顶层写 install.toml
    （channel = "script"，bundle 是 agent 或 core，`miyu upgrade` 照它自己升级）；只留当前的和上一版；
  - 把 current 加进当前用户的 PATH（只写一次，只动用户自己的环境变量）。
不要管理员。数据根（%USERPROFILE%\.miyu）装、卸都不碰。Windows PowerShell 5.1 和 PowerShell 7 都能跑。

编码：这个文件是不带 BOM 的 UTF-8，注释以外只有 ASCII（测试守着）。
  - Windows PowerShell 5.1 用 -File 跑不带 BOM 的脚本时照系统代码页解，中文字节会冒出它认作引号的弯引号，字符串就断了。
  - 带了 BOM，irm 交回的字符串开头留着 BOM 字符，[scriptblock]::Create 又认不出开头的注释块。
  - 所以给人看的中文写成 \uXXXX，照 [regex]::Unescape 解出来再用 {0} 填值（路径里的反斜杠不经过 Unescape）；注释里的中文读乱了也无妨。

挑哪一版照发行版订阅（releases.atom，施工 UP-5，同 `miyu upgrade` 的 UP-4）：它是普通网页，不算 GitHub API 的匿名额度，
共用出口的机器也不会因为限流装不上。不问 GitHub API。
测试用的两个环境变量：MIYU_INSTALL_FEED（订阅的地址）、MIYU_INSTALL_BASE（下载地址的前半）。
#>
[CmdletBinding()]
param(
    [switch]$Prerelease,
    [string]$Version = '',
    [switch]$Core,
    # PowerShell 自带一个 $HOME 变量（名字不分大小写），参数叫 -Home、变量另起名字。
    [Alias('Home')][switch]$HomeOnly,
    [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$Repo = 'miyu-agent/miyu'
$Feed = if ($env:MIYU_INSTALL_FEED) { $env:MIYU_INSTALL_FEED } else { "https://github.com/$Repo/releases.atom" }
$Base = if ($env:MIYU_INSTALL_BASE) { $env:MIYU_INSTALL_BASE } else { "https://github.com/$Repo/releases/download" }
$Programs = Join-Path $env:LOCALAPPDATA 'Programs'
$Lib = Join-Path $Programs 'Miyu'
# 版本目录（2026-11-30 主人定，照 Codex 独立安装的样子；miyu upgrade 的换法由 UP-8 照同一份布局做）：releases\<版本>\ 放压缩包第一层，
# current 是指向它的目录联接，PATH 写 current（只写一次），install.toml 在顶层。只留当前的和上一版。
$Releases = Join-Path $Lib 'releases'
$Current = Join-Path $Lib 'current'
$Target = 'windows-x86_64'

# 发版公钥：编号和 32 字节的 Ed25519 公钥（base64），同 crates/miyu-source/src/sign.rs 的 RELEASE（测试守着两边一样）。
$KeyId = 'ca6918041857843c'
$Key = 'LOj3CWiaD/hcIp5yRUzy6zAGKivZDP5Dl+5O51kupYs='

# 设了 LANG 的照它挑（同 install.sh），没设的照界面语言。名字别和下面函数的参数 $zh 撞：PowerShell 的变量名不分大小写。
$UseChinese = if ($env:LANG) { $env:LANG -like 'zh*' } else { (Get-UICulture).Name -like 'zh*' }

# 照语言挑一句：中文的照 \uXXXX 解，{0}、{1} 填 $values。
function Text([string]$zh, [string]$en, [object[]]$values) {
    $template = if ($UseChinese) { [regex]::Unescape($zh) } else { $en }
    return [string]::Format($template, $values)
}

# 呈现（施工 RL-19，同 install.sh 的 ui.sh，主人 2026-12-01 选的「分步打勾」）：开头一行加粗的标题；每一步做完印一行「✓ 步骤名  说明」，
# 没做全的（核不了签名）印「!」；装上的印「✓ Miyu <版本> 安装成功」和几条命令，要你知道的在下面印黄色的「!」；出错印
# 「✗ <哪一步>失败：<为什么>」。输出是控制台、没设 NO_COLOR 的才带颜色。Windows PowerShell 5.1 的老控制台显示不了 ✓ 这几个字：
# 不在 Windows Terminal 里（没有 WT_SESSION）、输出编码又不是 UTF-8 的，记号换成 [OK]、[X]、[!]。
$Redirected = [Console]::IsOutputRedirected
$Colored = (-not $Redirected) -and (-not $env:NO_COLOR)
$Fancy = ((-not $Redirected) -and $env:WT_SESSION) -or ([Console]::OutputEncoding.CodePage -eq 65001)
$Marks = if ($Fancy) {
    @{ Ok = [string][char]0x2713; Warn = '!'; Fail = [string][char]0x2717 }
} else {
    @{ Ok = '[OK]'; Warn = '[!] '; Fail = '[X] ' }
}
# 步骤名后面的说明对齐到哪一列，从步骤名的第一格数起（中文一个字占两格）。
$Column = if ($UseChinese) { 15 } else { 25 }
# 出错时说哪一步失败（Step 换掉）；成功那一块下面的提示印过没有。用哈希表装着，函数里改得到，不碰调用者的作用域。
$State = @{ Zh = '\u5b89\u88c5'; En = 'Install'; Noted = $false }

# 一整行：$indent、带颜色的记号、$text。不带颜色的一次写完（输出被接走时 -NoNewline 的几段会各成一行）。
function Write-Line([string]$indent, [string]$mark, [ConsoleColor]$color, [string]$text) {
    if ($Colored) {
        Write-Host -NoNewline $indent
        Write-Host -NoNewline -ForegroundColor $color $mark
        Write-Host (' ' + $text)
    } else {
        Write-Host ($indent + $mark + ' ' + $text)
    }
}

# 一段字占几格：中文、全角标点两格，别的一格。
function Get-Width([string]$text) {
    $width = 0
    foreach ($c in $text.ToCharArray()) { if ([int]$c -ge 0x2E80) { $width += 2 } else { $width += 1 } }
    return $width
}

# 名字补齐到 $Column 格再接说明；没有说明的只有名字。
function Get-Aligned([string]$name, [string]$detail) {
    if (-not $detail) { return $name }
    return $name + (' ' * [Math]::Max(1, $Column - (Get-Width $name))) + $detail
}

function Write-Title {
    $title = Text 'Miyu \u5b89\u88c5\u7a0b\u5e8f' 'Miyu installer' @()
    # 加粗用转义序列，控制台认不认看 SupportsVirtualTerminal（Windows PowerShell 5.1 的老控制台不一定认），不认的用亮白色。
    $vt = $Host.UI.PSObject.Properties['SupportsVirtualTerminal'] -and $Host.UI.SupportsVirtualTerminal
    if ($Colored -and $vt) {
        Write-Host ([char]27 + '[1m' + $title + [char]27 + '[0m')
    } elseif ($Colored) {
        Write-Host -ForegroundColor White $title
    } else {
        Write-Host $title
    }
    Write-Host ''
}

# 开始做哪一步（出错时说它失败）。
function Step([string]$zh, [string]$en) {
    $State.Zh = $zh
    $State.En = $en
}

# 这一步做完了；没做全的（$partly）印黄色的 !。
function Write-Done([string]$name, [string]$detail = '', [switch]$Partly) {
    if ($Partly) { Write-Line '  ' $Marks.Warn Yellow (Get-Aligned $name $detail) } else { Write-Line '  ' $Marks.Ok Green (Get-Aligned $name $detail) }
}

# 成功那一块下面的一行命令。
function Write-Hint([string]$name, [string]$command) {
    Write-Host ('  ' + (Get-Aligned $name $command))
}

# 要你知道、自己处理的，印在成功那一块下面，后面的命令一条一行、比那一句多缩进两格；第一条前面空一行。
function Write-Notice([string]$text, [string[]]$commands = @()) {
    if (-not $State.Noted) {
        Write-Host ''
        $State.Noted = $true
    }
    Write-Line '  ' $Marks.Warn Yellow $text
    foreach ($command in $commands) { Write-Host ('      ' + $command) }
}

# 最后一行（不缩进），前面空一行。
function Write-Last([string]$text, [switch]$Warn) {
    Write-Host ''
    if ($Warn) { Write-Line '' $Marks.Warn Yellow $text } else { Write-Line '' $Marks.Ok Green $text }
}

# 装上了：成功那一块。
function Write-Finished([string]$ver) {
    Write-Last (Text 'Miyu {0} \u5b89\u88c5\u6210\u529f' 'Miyu {0} installed' @($ver))
    Write-Host ''
    Write-Hint (Text '\u5f00\u59cb\u4f7f\u7528' 'Get started' @()) 'miyu'
    Write-Hint (Text '\u767b\u5f55\u65f6\u81ea\u52a8\u542f\u52a8' 'Start at login' @()) 'miyu service enable'
    Write-Hint (Text '\u5347\u7ea7' 'Upgrade' @()) 'miyu upgrade'
    Write-Hint (Text '\u5378\u8f7d' 'Uninstall' @()) (Get-SetupCommand @('-Uninstall'))
}

# 运行这个安装脚本的完整命令，照 README 里的写法，能直接复制运行；$extra 是加在后面的参数。
function Get-SetupCommand([string[]]$extra = @()) {
    return (@('& ([scriptblock]::Create((irm https://shorin.xyz/miyusetupforwindows)))') + $extra) -join ' '
}

# 照这一次的参数（-Prerelease、-Version、-Core）再加上 $extra，重新运行的完整命令。
function Get-Again([string[]]$extra = @()) {
    $given = @()
    if ($Prerelease) { $given += '-Prerelease' }
    if ($Version) { $given += @('-Version', $Version.TrimStart('v')) }
    if ($Core) { $given += '-Core' }
    return Get-SetupCommand ($given + $extra)
}

# 停下：抛出去，最外面（文件末尾）印成「✗ <这一步>失败：…」。$advice 是接着印的怎么办（Get-Advice 拼的几行）。
function Die([string]$zh, [string]$en, [object[]]$values = @(), [string[]]$advice = @()) {
    $failure = New-Object Exception (Text $zh $en $values)
    $failure.Data['advice'] = $advice
    throw $failure
}

# 「✗」那一行下面的一句怎么办，和几条能直接复制运行的命令（比那一句多缩进两格）。
function Get-Advice([string]$text, [string[]]$commands) {
    return @('    ' + $text) + @($commands | ForEach-Object { '      ' + $_ })
}

# 最外面接住的错：印「✗ <这一步>失败：<为什么>」。不是 Die 抛的（意料以外的）照它自己的说法。
function Write-Failure($record) {
    Write-Line '  ' $Marks.Fail Red (Text '{0}\u5931\u8d25\uff1a{1}' '{0} failed: {1}' @((Text $State.Zh $State.En @()), $record.Exception.Message))
    foreach ($line in @($record.Exception.Data['advice'])) { if ($line) { Write-Host $line } }
}

# 跑一个外部程序，交回退出码；它往标准错误写的不算 PowerShell 的错。
function Run([string]$exe, [string[]]$arguments) {
    $ErrorActionPreference = 'Continue'
    & $exe @arguments *> $null
    return $LASTEXITCODE
}

function Without-Lib([string]$path) {
    ($path -split ';' | Where-Object { $_ -and ($_.TrimEnd('\') -ne $Lib.TrimEnd('\')) -and ($_.TrimEnd('\') -ne $Current.TrimEnd('\')) }) -join ';'
}

# 装着的那一份的 miyu.exe：版本目录的 current\miyu.exe，rc.5 以前平铺的 miyu.exe；没装的是 $null。
function Get-HomeMiyu {
    foreach ($exe in @((Join-Path $Current 'miyu.exe'), (Join-Path $Lib 'miyu.exe'))) {
        if (Test-Path $exe) { return $exe }
    }
    return $null
}

# 停下装着的那一份的服务和核心（卸载、清旧布局以前）。
function Stop-Home {
    $miyu = Get-HomeMiyu
    if (-not $miyu) { return }
    $label = Text '\u505c\u6b62\u670d\u52a1\u548c\u6838\u5fc3' 'Stop service and core' @()
    $stopped = $true
    if ((Run $miyu @('service', 'disable')) -ne 0) {
        $stopped = $false
        Write-Done $label (Text '\u65e0\u6cd5\u79fb\u9664\u5f00\u673a\u542f\u52a8\u7684\u4efb\u52a1\u8ba1\u5212\uff0c\u7ee7\u7eed\uff08\u4e4b\u540e\u9700\u8981\u6309 packaging/README.md \u624b\u52a8\u5220\u9664\uff09' "couldn't remove the startup task; going on (remove it by hand as in packaging/README.md)" @()) -Partly
    }
    if ((Run $miyu @('core', 'stop')) -ne 0) {
        $stopped = $false
        Write-Done $label (Text '\u65e0\u6cd5\u505c\u6b62\u6838\u5fc3\uff0c\u7ee7\u7eed' "couldn't stop the core; going on" @()) -Partly
    }
    if ($stopped) { Write-Done $label }
}

# 删掉目录联接本身，不碰它指着的目录（Remove-Item -Recurse 在 5.1 上会删进联接里面）。
function Remove-Junction([string]$path) {
    if (Test-Path $path) { [IO.Directory]::Delete($path, $false) }
}

# current 指的版本（releases\<版本> 的 <版本>）；没有的是空。
function Get-CurrentVersion {
    if (-not (Test-Path $Current)) { return '' }
    $target = @((Get-Item $Current).Target)[0]
    if (-not $target) { return '' }
    return Split-Path -Leaf $target
}

# 删整个安装目录：先拆 current 联接，再删别的；删不掉的（还有程序开着）停下。
function Remove-Lib {
    try {
        Remove-Junction $Current
        Remove-Item -Recurse -Force $Lib
    } catch {
        $rerun = if ($Uninstall) { Get-SetupCommand @('-Uninstall') } else { Get-Again }
        Die '\u65e0\u6cd5\u5220\u9664 {0}\uff08{1}\uff09\uff1a\u8fd8\u6709 Miyu \u7684\u7a0b\u5e8f\u6b63\u5728\u8fd0\u884c' "can't remove {0} ({1}): a Miyu program is still running" @($Lib, $_.Exception.Message) `
            (Get-Advice (Text '\u5173\u6389\u7ec8\u7aef\u754c\u9762\u3001\u7f51\u9875\u754c\u9762\u8fd9\u4e9b Miyu \u7684\u7a0b\u5e8f\uff0c\u518d\u91cd\u65b0\u8fd0\u884c\uff1a' 'Close Miyu programs such as the terminal UI and the web UI, then run again:' @()) @($rerun))
    }
}

function Uninstall-Miyu {
    if (-not (Test-Path $Lib)) {
        Write-Line '' $Marks.Warn Yellow (Text '\u672a\u5b89\u88c5 Miyu\uff08{0} \u4e0d\u5b58\u5728\uff09' "Not installed ({0} doesn't exist)" @('%LOCALAPPDATA%\Programs\Miyu'))
        return
    }
    $marker = Join-Path $Lib 'install.toml'
    if (-not ((Test-Path $marker) -and (Select-String -Path $marker -Pattern '^channel = "script"' -Quiet))) {
        Die '{0} \u4e0d\u662f\u8fd9\u4e2a\u811a\u672c\u5b89\u88c5\u7684\uff08\u6ca1\u6709 install.toml\uff09\uff0c\u6ca1\u6709\u4fee\u6539\u5b83' "{0} wasn't installed by this script (no install.toml); leaving it alone" @($Lib)
    }
    Step '\u505c\u6b62\u670d\u52a1\u548c\u6838\u5fc3' 'Stopping the service and core'
    Stop-Home
    Step '\u5220\u9664' 'Removal'
    Remove-Lib
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    if ($userPath) {
        [Environment]::SetEnvironmentVariable('Path', (Without-Lib $userPath), 'User')
    }
    $env:Path = Without-Lib $env:Path
    Write-Done (Text '\u5220\u9664' 'Remove' @()) (Text '{0}\uff08\u4e5f\u4ece PATH \u91cc\u53bb\u6389\u4e86\uff09' '{0} (also taken off PATH)' @('%LOCALAPPDATA%\Programs\Miyu'))
    $data = if ($env:MIYU_HOME) { $env:MIYU_HOME } else { Join-Path $env:USERPROFILE '.miyu' }
    Write-Done (Text '\u4fdd\u7559\u6570\u636e' 'Keep data' @()) (Text '{0}\uff08\u5982\u679c\u4e0d\u518d\u9700\u8981\uff0c\u53ef\u4ee5\u81ea\u884c\u5220\u9664\uff09' "{0} (delete it yourself if you don't need it)" @($data))
    Write-Last (Text '\u5df2\u5378\u8f7d Miyu' 'Miyu is uninstalled' @())
}

# 订阅里每个 entry 的标签，照订阅的先后（同 crates/miyu-cli/src/upgrade/feed.rs、install.sh 的 feed_tags）：只认每个 <entry> 里
# 第一个 href 带 /releases/tag/ 的 <link>。正文 <content> 是转义过的网页，里面的 <、" 写成了 &lt;、&quot;，不会被认成链接。
# 没有 <feed、没有 </feed> 的（网页、空的、读到一半的）不是订阅，交回 $null；是订阅、一个 entry 都没有的交回空的列表。
function Get-FeedTags([string]$text) {
    $ordinal = [StringComparison]::Ordinal
    if ($text.IndexOf('<feed', $ordinal) -lt 0 -or $text.IndexOf('</feed>', $ordinal) -lt 0) { return $null }
    $tags = New-Object 'System.Collections.Generic.List[string]'
    $rest = $text
    while (($at = $rest.IndexOf('<entry', $ordinal)) -ge 0) {
        $rest = $rest.Substring($at + 6)
        # <entries 这样的别的元素不算。
        if ($rest.Length -eq 0 -or ">`t`r`n ".IndexOf($rest[0]) -lt 0) { continue }
        $stop = $rest.IndexOf('</entry>', $ordinal)
        if ($stop -lt 0) { $stop = $rest.Length }
        $entry = $rest.Substring(0, $stop)
        $rest = $rest.Substring($stop)
        while (($at = $entry.IndexOf('<link', $ordinal)) -ge 0) {
            $entry = $entry.Substring($at)
            $gt = $entry.IndexOf([char]'>')
            if ($gt -lt 0) { $gt = $entry.Length }
            $link = $entry.Substring(0, $gt)
            $entry = $entry.Substring($gt)
            $start = $link.IndexOf('href="', $ordinal)
            if ($start -lt 0) { continue }
            $href = $link.Substring($start + 6)
            $quote = $href.IndexOf([char]'"')
            if ($quote -lt 0) { continue }
            $href = $href.Substring(0, $quote)
            $start = $href.IndexOf('/releases/tag/', $ordinal)
            if ($start -lt 0) { continue }
            $tag = $href.Substring($start + 14)
            if ($tag -and -not $tag.Contains('/')) {
                $tags.Add($tag)
                break
            }
        }
    }
    return , $tags
}

# 能算的标签，新的在前（同 crates/miyu-cli/src/upgrade/plan.rs 的 candidates、install.sh 的 candidates）：
#   - 只认现在的版本号 v<年>.<月>.<第几版>，可以接 -<预发布>（设计 59）：仓库里还留着旧版 Miyu 的发行版（v0.7.x）和早先演练的
#     v0.0.0，它们的包不是这个脚本装得了的，一律跳过（施工 WD-8）。
#   - 订阅里没有「预发布」的标记，照标签认：带 - 的（v2026.11.0-rc.1）是预发布，只在 $pre 时算。
#   - 照版本号排（semver）：给每个标签拼一个按字节排就对的键（同 install.sh），照 Ordinal 排。同一个版本只算一次。
function Get-Candidates([string[]]$tags, [bool]$pre) {
    $keys = New-Object 'System.Collections.Generic.List[string]'
    $found = New-Object 'System.Collections.Generic.List[string]'
    foreach ($tag in $tags) {
        if (-not ($tag -cmatch '^v([0-9]{4}\.[0-9]+\.[0-9]+)(-([0-9A-Za-z]+(\.[0-9A-Za-z]+)*))?$')) { continue }
        $core = $Matches[1]
        $preText = $Matches[3]
        if ($preText -and -not $pre) { continue }
        $key = (($core -split '\.') | ForEach-Object { $_.PadLeft(20, [char]'0') }) -join '.'
        if ($preText) {
            # 每段后面跟一个 !（比数字、字母都小），段少的就排在前面；都是数字的段照数字比，排在字前面。
            $key += '-'
            foreach ($field in ($preText -split '\.')) {
                if ($field -cmatch '^[0-9]+$') { $key += '0' + $field.PadLeft(20, [char]'0') + '!' } else { $key += '1' + $field + '!' }
            }
        } else {
            # 正式版的 ~ 排在预发布的 - 后面。
            $key += '~'
        }
        $keys.Add($key)
        $found.Add($tag)
    }
    $keyArray = $keys.ToArray()
    $tagArray = $found.ToArray()
    [Array]::Sort($keyArray, $tagArray, [StringComparer]::Ordinal)
    $ordered = New-Object 'System.Collections.Generic.List[string]'
    $last = $null
    for ($i = $keyArray.Length - 1; $i -ge 0; $i--) {
        if ($keyArray[$i] -cne $last) { $ordered.Add($tagArray[$i]) }
        $last = $keyArray[$i]
    }
    return , $ordered
}

# 没拿到的回应的 HTTP 状态码；连不上的是 0。
function Get-Status($failure) {
    if ($failure.Exception.Response) { return [int]$failure.Exception.Response.StatusCode }
    return 0
}

# 挑一个能装的发布（同 miyu upgrade，crates/miyu-cli/src/upgrade/flow.rs 的 usable，施工 UP-4）：读订阅，下载地址照标签拼，从新到旧
# 一个一个试，SHA256SUMS 回 404 的（作废的 rc.3 那样：订阅里有、没传包）跳过、接着试更旧的；回别的错的停下。交回
# @{ Tag; Tags }：Tag 是挑中的标签（都不成的空字符串），它的 SHA256SUMS 已经下到 $sums；Tags 是订阅里全部的标签。
function Find-Release([bool]$pre, [string]$work, [string]$sums) {
    $feedFile = Join-Path $work 'releases.atom'
    try {
        Invoke-WebRequest -Uri $Feed -OutFile $feedFile -UseBasicParsing
    } catch {
        $code = Get-Status $_
        if ($code) { Die 'GitHub \u8fd4\u56de HTTP {0}\uff08{1}\uff09' 'GitHub answered {0} ({1})' @($code, $Feed) }
        Die '\u65e0\u6cd5\u8fde\u63a5 GitHub\uff08{0}\uff09\uff1a{1}' "can't reach GitHub ({0}): {1}" @($Feed, $_.Exception.Message)
    }
    $tags = $null
    try {
        # 不是 UTF-8 的不是订阅（照 feed.rs）：解码器碰到坏字节就抛。
        $tags = Get-FeedTags ([IO.File]::ReadAllText($feedFile, (New-Object Text.UTF8Encoding $false, $true)))
    } catch {
        $tags = $null
    }
    if ($null -eq $tags) {
        Die '\u65e0\u6cd5\u8bfb\u53d6\u53d1\u884c\u7248\u5217\u8868\uff1a{0} \u8fd4\u56de\u7684\u4e0d\u662f Atom \u8ba2\u9605\uff0c\u68c0\u67e5\u7f51\u7edc\u6216\u4ee3\u7406\u540e\u91cd\u8bd5' "can't read the release list: {0} isn't an Atom feed; check your network or proxy and try again" @($Feed)
    }
    foreach ($tag in (Get-Candidates $tags $pre)) {
        $url = "$Base/$tag/SHA256SUMS"
        try {
            Invoke-WebRequest -Uri $url -OutFile $sums -UseBasicParsing
            return @{ Tag = $tag; Tags = $tags }
        } catch {
            $code = Get-Status $_
            if ($code -eq 404) { continue }
            if ($code) { Die 'GitHub \u8fd4\u56de HTTP {0}\uff08{1}\uff09' 'GitHub answered {0} ({1})' @($code, $url) }
            Die '\u65e0\u6cd5\u8fde\u63a5 GitHub\uff08{0}\uff09\uff1a{1}' "can't reach GitHub ({0}): {1}" @($url, $_.Exception.Message)
        }
    }
    return @{ Tag = ''; Tags = $tags }
}

function Fetch([string]$url, [string]$to) {
    try {
        Invoke-WebRequest -Uri $url -OutFile $to -UseBasicParsing
    } catch {
        Die '\u65e0\u6cd5\u4e0b\u8f7d {0}\uff08{1}\uff09' "can't download {0} ({1})" @($url, $_.Exception.Message)
    }
}

# 下载压缩包：输出是控制台的画一行进度条，下完擦掉；被接走的不画。不用 Invoke-WebRequest 自己的进度条：5.1 上它画在窗口顶上，
# 还让下载慢好几倍。系统代理、TLS 1.2 同 Invoke-WebRequest（都走 .NET 默认的设置）。
function Save-Download([string]$url, [string]$to) {
    $draw = -not $Redirected
    $drawn = $false
    try {
        $request = [Net.WebRequest]::Create($url)
        $response = $request.GetResponse()
        try {
            $total = $response.ContentLength
            $in = $response.GetResponseStream()
            $out = [IO.File]::Create($to)
            try {
                $buffer = New-Object byte[] 65536
                $done = 0
                $shown = [DateTime]::MinValue
                while (($n = $in.Read($buffer, 0, $buffer.Length)) -gt 0) {
                    $out.Write($buffer, 0, $n)
                    $done += $n
                    if ($draw -and $total -gt 0 -and ([DateTime]::UtcNow - $shown).TotalMilliseconds -ge 100) {
                        $filled = [int][Math]::Floor(40 * $done / $total)
                        $bar = '    [' + ('#' * $filled) + ('.' * (40 - $filled)) + '] ' + [string][int][Math]::Floor(100 * $done / $total) + '%'
                        Write-Host -NoNewline ("`r" + $bar)
                        $drawn = $true
                        $shown = [DateTime]::UtcNow
                    }
                }
            } finally {
                $out.Close()
                $in.Close()
            }
        } finally {
            $response.Close()
        }
    } catch {
        Die '\u65e0\u6cd5\u4e0b\u8f7d {0}\uff08{1}\uff09' "can't download {0} ({1})" @($url, $_.Exception.Message)
    } finally {
        if ($drawn) { Write-Host -NoNewline ("`r" + (' ' * 60) + "`r") }
    }
}

# 几个文件加起来多大，「28.2 MB」这样（小数点照 . 写，不跟区域设置）。
function Get-Size([string]$path) {
    return ((Get-Item $path).Length / 1MB).ToString('0.0', [Globalization.CultureInfo]::InvariantCulture) + ' MB'
}

# 照写在这里的公钥核 SHA256SUMS 的签名。核得了却核不过的停；没有 openssl、openssl 不认 Ed25519 的接着装，交回为什么没核
# （「核对」那一步印出来）；核过的交回空字符串。
function Test-Signature([string]$sums, [string]$sigFile, [string]$work) {
    $sig = Get-Content -Raw $sigFile | ConvertFrom-Json
    if ($sig.key -ne $KeyId) {
        Die 'SHA256SUMS \u7684\u7b7e\u540d\u6765\u81ea\u5176\u4ed6\u5bc6\u94a5\uff08{0}\uff09\uff0c\u4e0d\u5b89\u88c5' 'SHA256SUMS is signed by another key ({0}); not installing' @($sig.key)
    }
    $openssl = Get-Command openssl -ErrorAction SilentlyContinue
    if (-not $openssl) {
        return (Text '\u6ca1\u6709\u6838\u5bf9\u7b7e\u540d\uff08\u8fd9\u53f0\u673a\u5668\u6ca1\u6709 openssl\uff0cWindows \u81ea\u5e26\u7684\u5de5\u5177\u4e0d\u652f\u6301 Ed25519\uff0c\u4e0d\u662f\u7b7e\u540d\u6709\u95ee\u9898\uff09\uff0c\u53ea\u6838\u5bf9\u4e86 SHA-256' `
            "signature not checked (no openssl here, and Windows' own tools don't support Ed25519; the signature isn't broken); checked SHA-256 only" @())
    }
    $openssl = $openssl.Source
    # Ed25519 公钥的 DER 前缀（RFC 8410）加上 32 字节的公钥。
    [byte[]]$prefix = 0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00
    $der = $prefix + [Convert]::FromBase64String($Key)
    $pem = Join-Path $work 'release.pem'
    [IO.File]::WriteAllText($pem, "-----BEGIN PUBLIC KEY-----`n$([Convert]::ToBase64String($der))`n-----END PUBLIC KEY-----`n")
    $raw = Join-Path $work 'sums.sig'
    [IO.File]::WriteAllBytes($raw, [Convert]::FromBase64String([string]$sig.signature))
    $ErrorActionPreference = 'Continue'
    $help = (& $openssl pkeyutl -help 2>&1 | Out-String)
    $ErrorActionPreference = 'Stop'
    if ((Run $openssl @('pkey', '-pubin', '-in', $pem, '-noout')) -ne 0 -or $help -notmatch '-rawin') {
        return (Text '\u6ca1\u6709\u6838\u5bf9\u7b7e\u540d\uff08\u8fd9\u53f0\u673a\u5668\u7684 openssl \u4e0d\u652f\u6301 Ed25519\uff0c\u4e0d\u662f\u7b7e\u540d\u6709\u95ee\u9898\uff09\uff0c\u53ea\u6838\u5bf9\u4e86 SHA-256' `
            "signature not checked (this machine's openssl doesn't support Ed25519; the signature isn't broken); checked SHA-256 only" @())
    }
    if ((Run $openssl @('pkeyutl', '-verify', '-pubin', '-inkey', $pem, '-rawin', '-in', $sums, '-sigfile', $raw)) -ne 0) {
        Die 'SHA256SUMS \u7684\u7b7e\u540d\u6838\u5bf9\u5931\u8d25\uff0c\u4e0d\u5b89\u88c5' "the signature on SHA256SUMS doesn't match; not installing"
    }
    return ''
}

# 「核对」那一步做完：核过签名的打勾；没核的印「!」、为什么和怎么自己核。
function Write-Checked([string]$unsigned) {
    if (-not $unsigned) {
        Write-Done (Text '\u6838\u5bf9\u7b7e\u540d\u548c\u54c8\u5e0c' 'Check signature and hash' @())
        return
    }
    Write-Done (Text '\u6838\u5bf9\u54c8\u5e0c' 'Check hash' @()) $unsigned -Partly
    Write-Host ('    ' + (Text '\u5982\u679c\u8981\u6838\u5bf9\u7b7e\u540d\uff0c\u8fd0\u884c\uff1agh attestation verify <\u6587\u4ef6> -R {0}' 'To check the signature: gh attestation verify <file> -R {0}' @($Repo)))
}

function Install-Miyu {
    if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
        Die '\u6ca1\u6709 {0} \u7684 Windows \u53d1\u884c\u5305\uff08\u76ee\u524d\u53ea\u6709 x86_64 \u7684\u53d1\u884c\u5305\uff09' 'no Windows release for {0} (only x86_64)' @($env:PROCESSOR_ARCHITECTURE)
    }
    $marker = Join-Path $Lib 'install.toml'
    if ((Test-Path $Lib) -and -not ((Test-Path $marker) -and (Select-String -Path $marker -Pattern '^channel = "script"' -Quiet))) {
        Die '{0} \u5df2\u5b58\u5728\uff0c\u4f46\u4e0d\u662f\u8fd9\u4e2a\u811a\u672c\u5b89\u88c5\u7684\uff0c\u9700\u8981\u5148\u628a\u5b83\u79fb\u8d70' "{0} exists but wasn't installed by this script; move it away first" @($Lib)
    }

    New-Item -ItemType Directory -Force -Path $Programs | Out-Null
    # 暂存放在 Programs 下：和装的地方同一块盘，最后一步只是改名。
    $work = Join-Path $Programs ('.miyu-install.' + [IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Path $work | Out-Null
    try {
        Step '\u67e5\u627e\u7248\u672c' 'Version lookup'
        $sums = Join-Path $work 'SHA256SUMS'
        $sigFile = Join-Path $work 'SHA256SUMS.sig'
        $wanted = $Version.TrimStart('v')
        if ($wanted) {
            # 指定了版本的不读订阅。
            $tag = "v$wanted"
            Fetch "$Base/$tag/SHA256SUMS" $sums
        } elseif ($Prerelease) {
            $tag = (Find-Release $true $work $sums).Tag
            if (-not $tag) { Die '\u672a\u627e\u5230\u53ef\u7528\u7684\u53d1\u884c\u7248' 'no release found' }
        } else {
            $found = Find-Release $false $work $sums
            $tag = $found.Tag
            if (-not $tag) {
                # 订阅里有预发布的提示加 -Prerelease（同 plan::has_pre）。
                $pres = @((Get-Candidates $found.Tags $true) | Where-Object { $_.Contains('-') })
                if ($pres.Count -gt 0) {
                    Die '\u8fd8\u6ca1\u6709\u6b63\u5f0f\u7248' 'no stable release yet' @() (Get-Advice (Text '\u5982\u679c\u8981\u5b89\u88c5\u9884\u53d1\u5e03\u7248\uff0c\u8fd0\u884c\uff1a' 'To install a pre-release, run:' @()) @(Get-Again @('-Prerelease')))
                }
                Die '\u672a\u627e\u5230\u53ef\u7528\u7684\u53d1\u884c\u7248' 'no release found'
            }
        }
        $ver = $tag.Substring(1)
        if ($wanted) { Write-Done (Text '\u627e\u5230\u6307\u5b9a\u7248\u672c' 'Find given version' @()) $ver } else { Write-Done (Text '\u627e\u5230\u6700\u65b0\u7248\u672c' 'Find latest version' @()) $ver }
        $bundle = if ($Core) { 'core' } else { 'agent' }
        $what = if ($Core) { Text '\u6838\u5fc3' 'core only' @() } else { Text '\u7ec8\u7aef\u7248' 'terminal edition' @() }
        $name = if ($Core) { "miyu-core-$ver-$Target" } else { "miyu-$ver-$Target" }
        $archive = "$name.zip"
        $release = Join-Path $Releases $ver
        $previous = Get-CurrentVersion
        # 这一版已经在 releases\ 里、装的又是同一份（终端版带 miyu-tui.exe，只有核心的不带）：不下载，只换 current。
        $hasTui = Test-Path (Join-Path $release 'miyu-tui.exe')
        $have = (Test-Path (Join-Path $release 'miyu.exe')) -and ($hasTui -ne [bool]$Core)
        if ($have -and $previous -eq $ver) {
            Write-Last (Text '\u5df2\u5b89\u88c5 Miyu {0}\uff08{1}\uff09\uff1b\u5982\u679c\u8981\u5347\u7ea7\uff0c\u8fd0\u884c miyu upgrade' 'Miyu {0} is already installed ({1}); use miyu upgrade to upgrade' @($ver, '%LOCALAPPDATA%\Programs\Miyu'))
            return
        }

        if (-not $have) {
            Step '\u6838\u5bf9\u7b7e\u540d\u548c\u54c8\u5e0c' 'Check'
            Fetch "$Base/$tag/SHA256SUMS.sig" $sigFile
            $unsigned = Test-Signature $sums $sigFile $work
            $want = ''
            foreach ($line in Get-Content $sums) {
                $parts = $line -split '\s+', 2
                if ($parts.Count -eq 2 -and ($parts[1] -eq $archive -or $parts[1] -eq "*$archive")) { $want = $parts[0].ToLower() }
            }
            if (-not $want) { Die 'SHA256SUMS \u91cc\u6ca1\u6709 {0}' "{0} isn't listed in SHA256SUMS" @($archive) }
            Step '\u4e0b\u8f7d' 'Download'
            $zip = Join-Path $work $archive
            Save-Download "$Base/$tag/$archive" $zip
            Write-Done (Text '\u4e0b\u8f7d' 'Download' @()) (Text '{0}\uff08{1}\uff09' '{0} ({1})' @($what, (Get-Size $zip)))
            Step '\u6838\u5bf9\u7b7e\u540d\u548c\u54c8\u5e0c' 'Check'
            $got = (Get-FileHash -Algorithm SHA256 -Path $zip).Hash.ToLower()
            if ($got -ne $want) { Die '{0} \u7684 SHA-256 \u548c\u6e05\u5355\u4e0d\u4e00\u81f4\uff0c\u4e0d\u5b89\u88c5' "the SHA-256 of {0} doesn't match; not installing" @($archive) }
            Write-Checked $unsigned
            Step '\u5b89\u88c5' 'Install'

            $unpacked = Join-Path $work 'unpacked'
            try {
                Expand-Archive -Path $zip -DestinationPath $unpacked
            } catch {
                Die '\u65e0\u6cd5\u89e3\u538b {0}\uff08{1}\uff09' "can't unpack {0} ({1})" @($archive, $_.Exception.Message)
            }
            $top = Join-Path $unpacked $name
            if (-not ((Test-Path (Join-Path $top 'miyu.exe')) -and (Test-Path (Join-Path $top 'resources')))) {
                Die '{0} \u91cc\u7f3a\u5c11\u6587\u4ef6' '{0} is missing files' @($archive)
            }
            $ErrorActionPreference = 'Continue'
            $reported = [string](& (Join-Path $top 'miyu.exe') --version 2>$null)
            $ErrorActionPreference = 'Stop'
            if ($reported.Trim() -ne "miyu $ver") {
                Die '\u65b0\u7248 miyu --version \u62a5\u544a\u7684\u662f\u300c{0}\u300d\uff0c\u5e94\u4e3a {1}' 'the new miyu --version says "{0}", not {1}' @($reported, $ver)
            }
        }

        # rc.5 以前平铺的旧布局：停下它的服务、核心，整个清掉（发版前不做旧兼容）。
        if ((Test-Path (Join-Path $Lib 'miyu.exe')) -and -not (Test-Path $Current)) {
            Step '\u6e05\u6389\u65e7\u7248\u672c' 'Old copy removal'
            Stop-Home
            Remove-Lib
            $previous = ''
            Write-Done (Text '\u6e05\u6389\u65e7\u7248\u672c' 'Remove old copy' @()) (Text '\u4ee5\u524d\u5e73\u94fa\u5728 {0} \u4e0b\u7684\u90a3\u4e00\u4efd' 'the earlier copy laid out flat in {0}' @('%LOCALAPPDATA%\Programs\Miyu'))
        }
        Step '\u5b89\u88c5' 'Install'
        New-Item -ItemType Directory -Force -Path $Releases | Out-Null
        if (-not $have) {
            if (Test-Path $release) { Remove-Item -Recurse -Force $release }
            Move-Item -Path $top -Destination $release
        }
        $utf8 = New-Object Text.UTF8Encoding $false
        $marker = [regex]::Unescape('# \u5b89\u88c5\u811a\u672c\u88c5\u7684\uff08\u65bd\u5de5 RL-3\u3001RL-11\uff09\uff1amiyu upgrade \u7167\u5b83\u8ba4\u88c5\u6cd5\uff1bbundle \u662f\u88c5\u7684\u54ea\u4e00\u4efd\uff1b\u7248\u672c\u5728 releases\\uff0ccurrent \u6307\u7740\u7528\u7684\u90a3\u4e00\u7248\u3002') + "`nchannel = `"script`"`nbundle = `"$bundle`"`n"
        [IO.File]::WriteAllText((Join-Path $Lib 'install.toml'), $marker, $utf8)
        Remove-Junction $Current
        New-Item -ItemType Junction -Path $Current -Target $release | Out-Null
        # 只留当前的和上一版；还有程序开着、删不掉的留着，下一次再删。
        foreach ($dir in @(Get-ChildItem -Directory $Releases)) {
            if (@($ver, $previous) -notcontains $dir.Name) { Remove-Item -Recurse -Force $dir.FullName -ErrorAction SilentlyContinue }
        }
    } finally {
        Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
    }

    # PATH 写 current，只写一次；rc.5 以前写的安装目录本身顺手去掉。
    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $entries = @(if ($userPath) { $userPath -split ';' } else { @() }) | Where-Object { $_ -and ($_.TrimEnd('\') -ne $Lib.TrimEnd('\')) }
    $added = $false
    if (-not ($entries | Where-Object { $_.TrimEnd('\') -eq $Current })) {
        $entries = @($entries) + $Current
        $added = $true
    }
    [Environment]::SetEnvironmentVariable('Path', (@($entries) -join ';'), 'User')
    if (($env:Path -split ';') -notcontains $Current) { $env:Path = "$env:Path;$Current" }
    if ($have) {
        Write-Done (Text '\u5b89\u88c5' 'Install' @()) (Text '{0}\uff08\u8fd9\u4e00\u7248\u5df2\u7ecf\u4e0b\u8f7d\u8fc7\uff0c\u76f4\u63a5\u6362\u8fc7\u53bb\uff09' '{0} (this version was already downloaded; switched to it)' @('%LOCALAPPDATA%\Programs\Miyu'))
    } else {
        Write-Done (Text '\u5b89\u88c5' 'Install' @()) '%LOCALAPPDATA%\Programs\Miyu'
    }

    Write-Finished $ver
    if ($added) {
        Write-Notice (Text '\u5df2\u628a {0} \u52a0\u5165\u4f60\u7684 PATH\uff1a\u65b0\u6253\u5f00\u7684\u7ec8\u7aef\u91cc\u53ef\u4ee5\u76f4\u63a5\u8fd0\u884c miyu' 'Added {0} to your PATH: new terminals will find miyu' @($Current))
    }
    if ($previous -and $previous -ne $ver) {
        Write-Notice (Text '\u4e0a\u4e00\u7248 {0} \u8fd8\u7559\u5728 {1}\uff1b\u5df2\u7ecf\u5728\u8fd0\u884c\u7684\u6838\u5fc3\u4ecd\u7136\u662f\u65e7\u7248\uff0c\u8fd0\u884c miyu core stop \u4ee5\u540e\u4e0b\u6b21\u542f\u52a8\u7684\u5c31\u662f\u65b0\u7248' 'The previous version {0} is kept in {1}; a core that is already running is still the old one, so run miyu core stop and the next start uses the new one' @($previous, $Releases))
    }
    # 用 msi 装的桌面版（施工 RL-10；只装给当前用户，目录和这个脚本的错开，主人 2026-11-30 定）：不碰它，说一句。
    $desktop = Join-Path $Programs 'Miyu Desktop'
    if (Test-Path (Join-Path $desktop 'miyu.exe')) {
        Write-Notice (Text '\u684c\u9762\u7248\uff08msi\uff09\u88c5\u5728 {0}\uff0c\u8fd9\u4e2a\u811a\u672c\u4e0d\u4f1a\u6539\u52a8\u5b83\uff1b\u4e24\u4efd\u5404\u5e26\u4e00\u4efd\u6838\u5fc3\uff0c\u5347\u7ea7\u65f6\u4e00\u8d77\u5347\u5230\u540c\u4e00\u7248\u3002' 'The desktop edition (msi) is installed in {0}; this script leaves it alone. Each copy brings its own core; upgrade both to the same version.' @($desktop))
    }
}

# 最外面：出错的印成「✗ <这一步>失败：…」，不印 PowerShell 自己那一大段错误记录。用 -File 跑的（$PSCommandPath 有值）退出码照旧是 1；
# 在会话里照上面那样跑的只印出来，不 exit（exit 会关掉整个窗口）。
Write-Title
try {
    if ($Uninstall) { Step '\u5378\u8f7d' 'Uninstall'; Uninstall-Miyu } else { Install-Miyu }
} catch {
    Write-Failure $_
    if ($PSCommandPath) { exit 1 }
}
