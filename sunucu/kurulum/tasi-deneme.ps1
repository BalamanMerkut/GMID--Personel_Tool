# Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
# tasi.ps1'i Windows PowerShell 5.1'de sahte ssh/scp ile baştan sona dener (derlemede çalışır; hiçbir yere bağlanmaz).
$ErrorActionPreference = 'Stop'
$k = Join-Path ([IO.Path]::GetTempPath()) ('gmid-deneme-' + [Guid]::NewGuid().ToString('N'))
$pc = Join-Path $k 'GMID Sunucu'
New-Item -ItemType Directory $pc | Out-Null
Set-Content (Join-Path $pc 'gmid.db') 'x'
Set-Content (Join-Path $pc 'gmid-sunucu.env') 'GMID_BOT_TOKEN=deneme'
$betik = [ScriptBlock]::Create([IO.File]::ReadAllText((Join-Path $PSScriptRoot 'tasi.ps1'), [Text.Encoding]::UTF8))
$not = Join-Path $pc 'TASINDI.txt'
function Dene($ad, $ssh, $scp, $beklenen, $tasindi) {
  Remove-Item $not -ErrorAction SilentlyContinue
  Set-Content (Join-Path $k 's.cmd') $ssh -Encoding ASCII
  Set-Content (Join-Path $k 'c.cmd') $scp -Encoding ASCII
  $c = (& $betik -Ip '203.0.113.9' -Klasor $pc -Ssh (Join-Path $k 's.cmd') -Scp (Join-Path $k 'c.cmd') *>&1 | ForEach-Object { "$_" }) -join "`n"
  if ($c -notmatch $beklenen -or (Test-Path $not) -ne $tasindi) { Write-Output $c; throw "tasi.ps1 denemesi tutmadı: $ad" }
  if ($c -match 'RemoteException') { Write-Output $c; throw "boş satır yazısı: $ad" }
  if (-not (Test-Path (Join-Path $pc 'gmid.db'))) { throw 'gmid.db yerinde değil' }
  Write-Output "$ad : tamam"
}
$iyi = "@echo uyari 1>&2`r`n@echo. 1>&2`r`n@echo TAMAM https://203-0-113-9.sslip.io`r`n@exit /b 0"
Dene 'tasima' $iyi "@exit /b 0" 'Yeni adres: https://203-0-113-9\.sslip\.io' $true
Dene 'giris olmadi' "@echo Permission denied 1>&2`r`n@exit /b 255" "@exit /b 0" 'OLMADI: Sunucuya girilemedi' $false
Dene 'gonderilemedi' $iyi "@echo koptu 1>&2`r`n@exit /b 1" 'OLMADI: Veriler g' $false
Remove-Item $k -Recurse -Force
