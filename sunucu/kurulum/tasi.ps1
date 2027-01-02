# Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
# GMID sunucusunu bu Windows bilgisayarından kiralık sunucuya (Ubuntu 24.04) taşır. PowerShell'de:
#   irm https://raw.githubusercontent.com/BalamanMerkut/GMID--Personel_Tool/HEAD/sunucu/kurulum/tasi.ps1 | iex
#
# Sırası: 1) kiralık sunucuya GMID kurulur ve adresi denenir (buradaki sunucu çalışmaya devam eder),
# 2) buradaki sunucu durur, verileri gönderilir, 3) yeni sunucu denetlenir, 4) her gün yedek bu bilgisayara iner.
# Bir adım tutmazsa buradaki sunucu yeniden açılır. Buradaki hiçbir dosya silinmez.
# Sunucunun şifresi yalnız ssh penceresine yazılır; bu betik onu görmez ve saklamaz.
param(
  [string]$Ip,
  [string]$Klasor,
  [int]$Kapi = 22,
  [string]$Ssh = 'ssh',
  [string]$Scp = 'scp',
  [string]$Kurucu = 'https://raw.githubusercontent.com/BalamanMerkut/GMID--Personel_Tool/HEAD/sunucu/kurulum/kur.sh'
)

function Tasi {
  $ErrorActionPreference = 'Stop'
  try { [Console]::OutputEncoding = [Text.Encoding]::UTF8 } catch { }
  function Adim($m) { Write-Host ''; Write-Host "== $m" -ForegroundColor Yellow }
  function Iyi($m) { Write-Host $m -ForegroundColor Green }

  # Dış programlar bununla çalışır: PowerShell 5, 'Stop' kipinde onların hata yazısını görünce betiği yarıda kesebilir.
  function Yerel([scriptblock]$is) { $ErrorActionPreference = 'Continue'; & $is }

  foreach ($p in $Ssh, $Scp, 'tar') {
    if (-not (Get-Command $p -ErrorAction SilentlyContinue)) { throw "'$p' bulunamadı. Windows 10/11'de Ayarlar > Sistem > İsteğe bağlı özellikler > OpenSSH İstemcisi'ni ekle." }
  }

  # ---------- buradaki sunucu ----------
  $ad = 'gmid-sunucu-windows-x64'
  $acik = @(Get-Process -Name "$ad*" -ErrorAction SilentlyContinue)
  $exe = if ($acik.Count) { $acik[0].Path } else { $null }
  if (-not $Klasor -and $exe) { $Klasor = Split-Path $exe }
  while (-not $Klasor -or -not (Test-Path (Join-Path $Klasor 'gmid.db'))) {
    if ($Klasor) { Write-Host "Bu klasörde gmid.db yok: $Klasor" }
    $Klasor = (Read-Host 'GMID sunucusunun klasörünü yapıştır (içinde gmid.db olan klasör)').Trim().Trim('"')
  }
  if (-not $exe) { $exe = Join-Path $Klasor "$ad.exe" }
  $env_ = Join-Path (Split-Path $exe) 'gmid-sunucu.env'
  if (-not (Test-Path $env_)) { $env_ = Join-Path $Klasor 'gmid-sunucu.env' }
  if (-not (Test-Path $env_)) { throw "gmid-sunucu.env bulunamadı ($Klasor)" }
  Write-Host "Taşınacak sunucu: $Klasor"

  # ---------- kiralık sunucuya giriş ----------
  while ($Ip -notmatch '^\d{1,3}(\.\d{1,3}){3}$') { $Ip = (Read-Host 'Kiraladığın sunucunun IP adresi').Trim() }
  $hedef = "root@$Ip"
  $sshKlasor = Join-Path $HOME '.ssh'
  New-Item -ItemType Directory -Force $sshKlasor | Out-Null
  $anahtar = Join-Path $sshKlasor 'gmid_sunucu'
  if (-not (Test-Path $anahtar)) {
    # Boş parola: PowerShell 5 boş argümanı düşürdüğü için tırnaklar ayrıca verilir.
    $bos = if ($PSVersionTable.PSVersion.Major -ge 7) { '' } else { '""' }
    Yerel { & ssh-keygen -q -t ed25519 -N $bos -C gmid -f $anahtar }
    if ($LASTEXITCODE -ne 0) { throw 'Giriş anahtarı oluşturulamadı' }
  }
  $ortak = @('-o', 'StrictHostKeyChecking=accept-new', '-o', 'ConnectTimeout=15', '-o', 'ServerAliveInterval=15', '-i', $anahtar)
  $sshArg = $ortak + @('-p', "$Kapi", $hedef)

  # Yazıları ekrana geçirir, son satırları da döndürür.
  function Uzakta([string]$komut, [string]$olmazsa) {
    $eski = $ErrorActionPreference; $ErrorActionPreference = 'Continue'
    $c = @(& $Ssh @sshArg $komut 2>&1 | ForEach-Object { $s = if ($_ -is [Management.Automation.ErrorRecord]) { $_.Exception.Message } else { "$_" }; Write-Host "  $s"; $s })
    $ErrorActionPreference = $eski
    if ($LASTEXITCODE -ne 0) { throw $olmazsa }
    return $c
  }

  # Yazı göstermeden çalıştırır; çıkış kodu döner. (PowerShell 5, 'Stop' kipinde 2> ile gelen her yazıyı hata sayar.)
  function Sessiz([string]$komut) {
    $ErrorActionPreference = 'Continue'
    & $Ssh -o BatchMode=yes @sshArg $komut 2>&1 | Out-Null
    return $LASTEXITCODE
  }

  Adim '1/4 Kiralık sunucuya bağlanılıyor'
  if ((Sessiz 'true') -ne 0) {
    Write-Host 'Sunucunun şifresi sorulacak: yapıştırıp Enter''a bas (yazarken görünmez). "yes/no" sorarsa yes yaz.'
    $acikAnahtar = (Get-Content "$anahtar.pub" -Raw).Trim()
    Yerel { & $Ssh @sshArg "umask 077; mkdir -p ~/.ssh; echo '$acikAnahtar' >> ~/.ssh/authorized_keys" }
    if ($LASTEXITCODE -ne 0) {
      # Ubuntu, dışarıdan root girişinde doğru şifreyi bile varsayılan olarak kabul etmez.
      Write-Host ''
      Write-Host 'Şifre doğruysa sunucu dışarıdan şifreyle girişe kapalıdır. Firmanın panelindeki siyah ekrana (konsol) şunu yaz:' -ForegroundColor Yellow
      Write-Host "  printf 'PermitRootLogin yes\nPasswordAuthentication yes\n' > /etc/ssh/sshd_config.d/00-gmid.conf; systemctl restart ssh"
      Write-Host 'Sonra bu betiği yeniden çalıştır. Taşıma bitince bu izin kendiliğinden kapanır.'
      throw 'Sunucuya girilemedi'
    }
  }
  # Anahtar çalışıyor: şifreyle giriş için geçici açılan izin kapanır (şifre deneyen robotlara karşı).
  $null = Sessiz 'if [ -f /etc/ssh/sshd_config.d/00-gmid.conf ]; then rm -f /etc/ssh/sshd_config.d/00-gmid.conf; systemctl reload ssh || systemctl restart ssh; fi'
  if ((Sessiz 'true') -ne 0) { throw 'Giriş anahtarı kabul edilmedi' }
  Iyi 'Bağlandı.'

  Adim '2/4 GMID kiralık sunucuya kuruluyor (birkaç dakika; buradaki sunucun hâlâ açık)'
  $kur = "export GMID_IP=$Ip; curl -fsSL $Kurucu -o /root/gmid-kur.sh && bash /root/gmid-kur.sh"
  $c = Uzakta $kur 'Kurulum tamamlanamadı. Buradaki sunucun açık, hiçbir şey değişmedi. Yukarıdaki yazıları bana gönder.'
  if (-not ($c -match '^(TAMAM|GECICI) ')) { throw 'Kurulum bitmedi. Buradaki sunucun açık, hiçbir şey değişmedi. Yukarıdaki yazıları bana gönder.' }

  Adim '3/4 Veriler taşınıyor (bu sırada bot birkaç dakika kapalı)'
  $not = Join-Path (Split-Path $exe) 'TASINDI.txt'
  $calisma = Join-Path ([IO.Path]::GetTempPath()) ('gmid-tasi-' + [Guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory $calisma | Out-Null
  $bitti = $false
  try {
    foreach ($p in $acik) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    if ($acik.Count) { $acik | Wait-Process -Timeout 20 -ErrorAction SilentlyContinue }
    $pidDosya = Join-Path $Klasor 'cloudflared.pid'
    if (Test-Path $pidDosya) {
      $no = (Get-Content $pidDosya -Raw).Trim()
      if ($no -match '^\d+$') { Get-Process -Id $no -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -eq 'cloudflared' } | Stop-Process -Force }
    }
    Start-Sleep 1
    Copy-Item $env_ (Join-Path $calisma 'gmid-sunucu.env')
    foreach ($d in 'gmid.db', 'gmid.db-wal', 'gmid.db-shm') {
      $y = Join-Path $Klasor $d
      if (Test-Path $y) { Copy-Item $y $calisma }
    }
    $paket = Join-Path $calisma 'gmid-tasi.tar'
    $liste = @(Get-ChildItem $calisma -File | ForEach-Object { $_.Name })
    $tarArg = @('-cf', $paket, '-C', $calisma) + $liste
    $alt = @('resim', 'klip' | Where-Object { Test-Path (Join-Path $Klasor $_) })
    if ($alt.Count) { $tarArg += @('-C', $Klasor) + $alt }
    Yerel { & tar @tarArg }
    if ($LASTEXITCODE -ne 0) { throw 'Veriler paketlenemedi' }
    Write-Host ("Gönderiliyor: {0:N1} MB" -f ((Get-Item $paket).Length / 1MB))
    Yerel { & $Scp @ortak -P "$Kapi" $paket "${hedef}:/root/gmid-tasi.tar" }
    if ($LASTEXITCODE -ne 0) { throw 'Veriler gönderilemedi' }
    $c = Uzakta "export GMID_IP=$Ip; bash /root/gmid-kur.sh --veri /root/gmid-tasi.tar" 'Veriler yeni sunucuda açılamadı'
    $son = @($c -match '^(TAMAM|GECICI) ')
    if (-not $son.Count) { throw 'Yeni sunucu açılmadı' }
    $adres = if ($son[-1] -match '^TAMAM (https://\S+)') { $Matches[1] } else { $null }
    $bitti = $true
  } finally {
    Remove-Item $calisma -Recurse -Force -ErrorAction SilentlyContinue
    if (-not $bitti) {
      # Yeni sunucudaki bot susar, buradaki geri açılır: aynı anda iki bot çalışmaz.
      $null = Sessiz 'systemctl disable --now gmid-sunucu gmid-guncelle.timer; rm -f /root/gmid-tasi.tar'
      if ($acik.Count -and (Test-Path $exe)) {
        Start-Process $exe -WorkingDirectory $Klasor
        Write-Host 'Taşıma tamamlanamadı; buradaki sunucun yeniden açıldı, hiçbir şey kaybolmadı.' -ForegroundColor Red
      }
    }
  }
  # Buradaki kopya yanlışlıkla açılmasın (aynı bot iki yerden cevap verirdi). Dosyalar yerinde kalır.
  $yazi = "GMID sunucusu kiralık sunucuya taşındı ($Ip). Burada açma: bot iki yerden cevap verir, altınlar karışır.`r`nYine de buradan çalıştırman gerekirse önce bu dosyayı sil: $not`r`n"
  [IO.File]::WriteAllText($not, $yazi, (New-Object Text.UTF8Encoding $false))
  if (Get-Command reg.exe -ErrorAction SilentlyContinue) {
    & cmd.exe /c 'reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "GMID Sunucusu" /f >nul 2>nul'
  }
  Iyi 'Taşındı.'

  Adim '4/4 Her gün bu bilgisayara yedek'
  try {
    $belgeler = [Environment]::GetFolderPath('MyDocuments')
    if (-not $belgeler) { $belgeler = $Klasor }
    $yedek = Join-Path $belgeler 'GMID Sunucu Yedek'
    New-Item -ItemType Directory -Force $yedek | Out-Null
    $betik = Join-Path $yedek 'yedek-al.ps1'
    $govde = @'
# GMID: kiralık sunucudaki en yeni günlük yedeği bu klasöre indirir, son 14 tanesini tutar.
$k = Split-Path $MyInvocation.MyCommand.Path
$o = @('-o','BatchMode=yes','-o','ConnectTimeout=20','-i','__ANAHTAR__')
$d = (& '__SSH__' @o -p __KAPI__ __HEDEF__ 'ls -1 /var/lib/gmid/yedek/gmid-*.db | tail -1' | Select-Object -Last 1)
if ($d -match '/(gmid-\d{4}-\d\d-\d\d\.db)$') {
  $y = Join-Path $k $Matches[1]
  & '__SCP__' @o -q -P __KAPI__ "__HEDEF__:$d" "$y.iniyor"
  if ($LASTEXITCODE -eq 0) { Move-Item -Force "$y.iniyor" $y }
  Get-ChildItem $k -Filter 'gmid-????-??-??.db' | Sort-Object Name -Descending | Select-Object -Skip 14 | Remove-Item
}
'@
    $govde = $govde.Replace('__ANAHTAR__', $anahtar).Replace('__SSH__', $Ssh).Replace('__SCP__', $Scp).Replace('__KAPI__', "$Kapi").Replace('__HEDEF__', $hedef)
    # PowerShell 5 Türkçe harfleri yalnız BOM'lu dosyada doğru okur.
    [IO.File]::WriteAllText($betik, $govde, (New-Object Text.UTF8Encoding $true))
    # Ayrı süreçte: Windows, dosyadan betik çalıştırmaya varsayılan olarak izin vermez.
    Yerel { & (Get-Process -Id $PID).Path -NoProfile -ExecutionPolicy Bypass -File $betik }
    if (-not (Get-ChildItem $yedek -Filter 'gmid-*.db')) { throw 'ilk yedek inmedi' }
    if (Get-Command Register-ScheduledTask -ErrorAction SilentlyContinue) {
      $is = New-ScheduledTaskAction -Execute 'conhost.exe' -Argument "--headless powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$betik`""
      $zaman = New-ScheduledTaskTrigger -Daily -At '13:20'
      $ayar = New-ScheduledTaskSettingsSet -StartWhenAvailable -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 15)
      Register-ScheduledTask -TaskName 'GMID sunucu yedegi' -Action $is -Trigger $zaman -Settings $ayar -Force | Out-Null
    }
    Iyi "Yedekler burada: $yedek"
  } catch { Write-Host "Yedek görevi kurulamadı ($_). Sunucu yine de kendi yedeğini alıyor." -ForegroundColor Yellow }

  Write-Host ''
  Iyi 'BİTTİ. Bilgisayarını kapatsan da bot ve oyun masaları çalışır.'
  if ($adres) { Write-Host "Yeni adres: $adres" }
  Write-Host 'Son adım: Discord''daki "Malikâneye bağlan" kartında Bağlan''a bas (arkadaşların da bir kez basacak).'
}

try { Tasi } catch { Write-Host ''; Write-Host "OLMADI: $($_.Exception.Message)" -ForegroundColor Red }
