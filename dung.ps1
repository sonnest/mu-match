# Thử, dựng app, rồi đóng thành dist\MU-Match.msi bằng Windows Installer có sẵn trong Windows.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
cargo test --quiet
if ($LASTEXITCODE) { exit $LASTEXITCODE }

$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PSScriptRoot 'target' }
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $HOME '.cargo' }
$rustup = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $HOME '.rustup' }

# Rust ghi đường dẫn mã nguồn vào exe; đổi thành tên chung để bản phát hành không lộ thư mục của máy dựng.
$flags = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = (@($flags, "--remap-path-prefix=$PSScriptRoot=mu-match", "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$rustup=rustup") | Where-Object { $_ }) -join [char]0x1F
cargo build --quiet --release
$env:CARGO_ENCODED_RUSTFLAGS = $flags
if ($LASTEXITCODE) { exit $LASTEXITCODE }

# Dừng nếu tệp còn chứa thư mục của máy dựng hoặc tên người dùng Windows.
function Assert-Clean([string]$File) {
    $find = @($PSScriptRoot, $target, $cargo, $rustup, $HOME | ForEach-Object {
        $full = [IO.Path]::GetFullPath($_)
        $top = ($full -split '[\\/]+' | Where-Object { $_ } | Select-Object -First 2) -join '\' # ổ đĩa và thư mục đầu tiên
        [regex]::Escape($top).Replace('\\', '[\\/]+') + '(?![a-z0-9])'
    })
    # Tên quá ngắn dễ trùng ngẫu nhiên trong phần nén, nên chỉ tìm khi nó nằm trong một đường dẫn.
    $name = [regex]::Escape($env:USERNAME) + '(?![a-z0-9])'
    $find += if ($env:USERNAME.Length -ge 4) { '(?<![a-z0-9])' + $name } else { '[\\/]' + $name }
    # Windows Installer có thể còn giữ tệp MSI vừa đóng, nên mở kiểu dùng chung.
    $stream = [IO.File]::Open($File, 'Open', 'Read', 'ReadWrite')
    $bytes = New-Object byte[] $stream.Length
    [void]$stream.Read($bytes, 0, $bytes.Length)
    $stream.Close()
    $texts = [Text.Encoding]::UTF8.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes), [Text.Encoding]::Unicode.GetString($bytes, 1, $bytes.Length - 1)
    foreach ($text in $texts) { foreach ($one in $find | Select-Object -Unique) { if ($text -match "(?i)$one") { throw "$(Split-Path $File -Leaf) còn lộ thông tin máy dựng: $($Matches[0])" } } }
}
Assert-Clean (Join-Path $target 'release\mu-match.exe')

$work = Join-Path $target 'msi'
$msi = Join-Path $PSScriptRoot 'dist\MU-Match.msi'
Remove-Item $work, $msi -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $work, (Split-Path $msi) | Out-Null
$exe = Join-Path $work 'mu-match.exe'
Copy-Item (Join-Path $target 'release\mu-match.exe') $exe
$version = [regex]::Match((Get-Content Cargo.toml -Raw), '(?m)^version = "([\d.]+)"').Groups[1].Value
$size = (Get-Item $exe).Length

# Tên tệp trong .cab phải trùng khóa của bảng File.
Copy-Item $exe (Join-Path $work 'App')
& makecab.exe /L $work (Join-Path $work 'App') app.cab | Out-Null
if ($LASTEXITCODE) { throw 'makecab hỏng' }

$tab = "`t"
function Write-Table([string]$Name, [string]$Columns, [string]$Types, [string]$Keys, [string[]]$Rows) {
    $lines = @($Columns, $Types, "$Name|$Keys") + $Rows | ForEach-Object { $_.Replace('|', $tab) }
    [IO.File]::WriteAllText((Join-Path $work "$Name.idt"), ($lines -join "`r`n") + "`r`n", [Text.Encoding]::ASCII)
}
$run = 'Software\Microsoft\Windows\CurrentVersion\Run'
$package = '{' + [guid]::NewGuid().ToString().ToUpper() + '}'
$product = '{' + [guid]::NewGuid().ToString().ToUpper() + '}'
$family = '{6E0B5C1B-2D0B-4E36-9F0B-8C6A1F5E7A41}' # không đổi giữa các bản, để bản mới thay bản cũ
Write-Table 'Property' 'Property|Value' 's72|l0' 'Property' @("ProductCode|$product", "UpgradeCode|$family", 'ProductName|MU Match', "ProductVersion|$version", 'Manufacturer|sonnest', 'ProductLanguage|1033',
    'ARPNOMODIFY|1', 'ARPNOREPAIR|1', 'ARPPRODUCTICON|AppIcon.ico', 'ARPURLINFOABOUT|https://github.com/sonnest/mu-match', 'SecureCustomProperties|OLDFOUND')
# Cột DefaultDir dùng | để ngăn tên ngắn và tên dài, nên ghi bằng ~ rồi đổi lại.
Write-Table 'Directory' 'Directory|Directory_Parent|DefaultDir' 's72|S72|l255' 'Directory' @('TARGETDIR||SourceDir', 'LocalAppDataFolder|TARGETDIR|.', 'ProgramsDir|LocalAppDataFolder|Programs', 'INSTALLDIR|ProgramsDir|MUMATCH~MU Match', 'ProgramMenuFolder|TARGETDIR|.')
$d = Join-Path $work 'Directory.idt'; [IO.File]::WriteAllText($d, [IO.File]::ReadAllText($d).Replace('~', '|'), [Text.Encoding]::ASCII)
Write-Table 'Component' 'Component|ComponentId|Directory_|Attributes|Condition|KeyPath' 's72|S38|s72|i2|S255|S72' 'Component' @(
    'Main|{0B6E4B52-9C0E-4C0D-8B2F-3B9E5B1D7C11}|INSTALLDIR|260||InstallDir',
    'Startup|{0B6E4B52-9C0E-4C0D-8B2F-3B9E5B1D7C12}|INSTALLDIR|260|NOT OLDFOUND OR HADSTARTUP|RunAtSignIn') # đã tắt mở cùng Windows thì bản mới giữ tắt
Write-Table 'Feature' 'Feature|Feature_Parent|Title|Description|Display|Level|Directory_|Attributes' 's38|S38|L64|L255|I2|i2|S72|i2' 'Feature' @('App||MU Match||1|1|INSTALLDIR|0')
Write-Table 'FeatureComponents' 'Feature_|Component_' 's38|s72' 'Feature_|Component_' @('App|Main', 'App|Startup')
Write-Table 'File' 'File|Component_|FileName|FileSize|Version|Language|Attributes|Sequence' 's72|s72|l255|i4|S72|S20|I2|i2' 'File' @("App|Main|mu-match.exe|$size|$version.0|0|512|1")
Write-Table 'Media' 'DiskId|LastSequence|DiskPrompt|Cabinet|VolumeLabel|Source' 'i2|i2|L64|S255|S32|S72' 'DiskId' @('1|1||#app.cab||')
Write-Table 'Registry' 'Registry|Root|Key|Name|Value|Component_' 's72|i2|l255|L255|L0|s72' 'Registry' @('InstallDir|1|Software\MU Match|InstallDir|[INSTALLDIR]|Main', "RunAtSignIn|1|$run|MU Match|`"[INSTALLDIR]mu-match.exe`"|Startup")
Write-Table 'Shortcut' 'Shortcut|Directory_|Name|Component_|Target|Arguments|Description|Hotkey|Icon_|IconIndex|ShowCmd|WkDir' 's72|s72|l128|s72|s72|S255|L255|I2|S72|I2|I2|S72' 'Shortcut' @('StartMenu|ProgramMenuFolder|MUMATCH~MU Match|Main|[#App]|||||||INSTALLDIR')
$d = Join-Path $work 'Shortcut.idt'; [IO.File]::WriteAllText($d, [IO.File]::ReadAllText($d).Replace('~', '|'), [Text.Encoding]::ASCII)
Write-Table 'Upgrade' 'UpgradeCode|VersionMin|VersionMax|Language|Attributes|Remove|ActionProperty' 's38|S20|S20|S255|i4|S255|s72' 'UpgradeCode|VersionMin|VersionMax|Language|Attributes' @("$family|0.0.0|99.0.0||257||OLDFOUND")
Write-Table 'AppSearch' 'Property|Signature_' 's72|s72' 'Property|Signature_' @('HADSTARTUP|RunValue', 'OLDDIR|DirValue')
Write-Table 'RegLocator' 'Signature_|Root|Key|Name|Type' 's72|i2|s255|S255|I2' 'Signature_' @("RunValue|1|$run|MU Match|18", 'DirValue|1|Software\MU Match|InstallDir|18')
Write-Table 'Signature' 'Signature|FileName|MinVersion|MaxVersion|MinSize|MaxSize|MinDate|MaxDate|Languages' 's72|s255|S20|S20|I4|I4|I4|I4|S255' 'Signature' @() # để trống, AppSearch đòi có bảng này
# Lúc gỡ hẳn mới xóa lịch, logo và cài đặt; lúc cập nhật thì hai thuộc tính này trống nên giữ nguyên.
Write-Table 'RemoveFile' 'FileKey|Component_|FileName|DirProperty|InstallMode' 's72|s72|L255|s72|i2' 'FileKey' @('L1|Main|*.png|LOGODIR|2', 'L2|Main|*.tam|LOGODIR|2', 'L3|Main||LOGODIR|2', 'D1|Main|*.txt|DATADIR|2', 'D2|Main|*.tam|DATADIR|2', 'D3|Main||DATADIR|2', 'D4|Main||INSTALLDIR|2')
Write-Table 'CustomAction' 'Action|Type|Source|Target' 's72|i2|S72|S255' 'Action' @('CloseApp|98|INSTALLDIR|"[INSTALLDIR]mu-match.exe" --tat', 'SetDir|51|INSTALLDIR|[OLDDIR]', 'SetData|51|DATADIR|[INSTALLDIR]data\', 'SetLogo|51|LOGODIR|[INSTALLDIR]data\logo\', 'OpenApp|210|App|')
Write-Table 'InstallExecuteSequence' 'Action|Condition|Sequence' 's72|S255|I2' 'Action' @('FindRelatedProducts||25', 'AppSearch||50', 'SetDir|OLDDIR AND NOT INSTALLDIR|60', # đã cài ở đâu thì cập nhật và gỡ ở đó
    'CostInitialize||800', 'FileCost||900', 'CostFinalize||1000', 'CloseApp|Installed OR OLDFOUND|1300', 'InstallValidate||1400',
    'SetData|REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE|1410', 'SetLogo|REMOVE="ALL" AND NOT UPGRADINGPRODUCTCODE|1420', 'RemoveExistingProducts||1450', 'InstallInitialize||1500', 'ProcessComponents||1600', 'UnpublishFeatures||1800',
    'RemoveRegistryValues||2600', 'RemoveShortcuts||3200', 'RemoveFiles||3500', 'InstallFiles||4000', 'CreateShortcuts||4500', 'WriteRegistryValues||5000', 'RegisterUser||6000', 'RegisterProduct||6100', 'PublishFeatures||6300', 'PublishProduct||6400',
    'InstallFinalize||6600', 'OpenApp|NOT REMOVE|6700')
Write-Table 'Icon' 'Name|Data' 's72|v0' 'Name' @()

function Invoke-Com($On, [string]$Member, [string]$Kind, [object[]]$With) {
    # COM không nhận giá trị còn bọc trong PSObject.
    $plain = @($With | ForEach-Object { if ($null -ne $_) { $_.PSObject.BaseObject } })
    try { $On.GetType().InvokeMember($Member, $Kind, $null, $On, $plain) } catch { throw "$Member $($plain -join ' | '): $($_.Exception.InnerException.Message)" }
}
$installer = New-Object -ComObject WindowsInstaller.Installer
$db = Invoke-Com $installer OpenDatabase InvokeMethod @($msi, 3)
foreach ($idt in Get-ChildItem $work -Filter *.idt) { [void](Invoke-Com $db Import InvokeMethod @($work, $idt.Name)) }
foreach ($s in @(@('_Streams', 'app.cab', "$work\app.cab"), @('Icon', 'AppIcon.ico', "$PSScriptRoot\icon.ico"))) {
    $record = Invoke-Com $installer CreateRecord InvokeMethod @(2)
    Invoke-Com $record StringData SetProperty @(1, $s[1])
    Invoke-Com $record SetStream InvokeMethod @(2, $s[2])
    $view = Invoke-Com $db OpenView InvokeMethod @("INSERT INTO ``$($s[0])`` (``Name``, ``Data``) VALUES (?, ?)")
    Invoke-Com $view Execute InvokeMethod @($record)
    Invoke-Com $view Close InvokeMethod $null
}
$info = Invoke-Com $db SummaryInformation GetProperty @(12)
foreach ($p in @(@(2, 'MU Match'), @(3, "MU Match $version"), @(4, 'sonnest'), @(7, 'x64;1033'), @(9, $package), @(14, 500), @(15, 10), @(19, 2))) { Invoke-Com $info Property SetProperty $p } # 15 = 10: nén, không cần quyền quản trị
Invoke-Com $info Persist InvokeMethod $null
Invoke-Com $db Commit InvokeMethod $null
Remove-Variable record, view, info, db, installer; [GC]::Collect(); [GC]::WaitForPendingFinalizers()
Assert-Clean $msi
Get-Item $msi | Select-Object Name, Length
