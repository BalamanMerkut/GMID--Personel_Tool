# Telif (c) 2025-2026 Merkut Studios. Tüm hakları saklıdır. Kopyalanamaz, değiştirilemez, dağıtılamaz; ayrıntı: LICENSE.
# GMID Tool: yazıcının tarayıcısından resim alır (Windows'un kendi tarama arabirimi, WIA).
# GMID_IS: "liste" bağlı tarayıcıları yazar; "tara" camdaki sayfayı GMID_RESIM dosyasına alır. Sonuç GMID_SONUC dosyasına.
$ErrorActionPreference = 'Stop'

function Yaz($o) {
  [IO.File]::WriteAllText($env:GMID_SONUC, ($o | ConvertTo-Json -Compress -Depth 4), (New-Object Text.UTF8Encoding $false))
}

function Bul($nesne, [int]$no) {
  foreach ($p in $nesne.Properties) { if ([int]$p.PropertyID -eq $no) { return $p } }
  return $null
}

# Ayarı verir; tarayıcı kabul etmezse eski değeriyle devam eder. Dönen: tarayıcının gerçekten kullandığı değer.
function Ayarla($nesne, [int]$no, [int]$deger) {
  $p = Bul $nesne $no
  if ($null -eq $p) { return 0 }
  try { $p.Value = $deger } catch { }
  $p = Bul $nesne $no
  if ([int]$p.Value -ne $deger) {
    try { [void][System.__ComObject].InvokeMember('Value', [Reflection.BindingFlags]::SetProperty, $null, $p, @($deger)) } catch { }
    $p = Bul $nesne $no
  }
  return [int]$p.Value
}

# Alan boyu: tarayıcının izin verdiği en büyük değeri aşmaz.
function Boyla($nesne, [int]$no, [int]$deger) {
  $p = Bul $nesne $no
  if ($null -eq $p) { return }
  try { if ([int]$p.SubType -eq 1 -and [int]$p.SubTypeMax -gt 0 -and $deger -gt [int]$p.SubTypeMax) { $deger = [int]$p.SubTypeMax } } catch { }
  [void](Ayarla $nesne $no $deger)
}

try {
  $wia = New-Object -ComObject WIA.DeviceManager
  $liste = @()
  $secilen = $null
  foreach ($d in $wia.DeviceInfos) {
    if ([int]$d.Type -ne 1) { continue }
    $ad = ''
    foreach ($p in $d.Properties) { if ($p.Name -eq 'Name') { $ad = [string]$p.Value } }
    $liste += @{ id = [string]$d.DeviceID; ad = $ad }
    if ($null -eq $secilen -or [string]$d.DeviceID -eq $env:GMID_AYGIT) { $secilen = $d }
  }
  if ($env:GMID_IS -eq 'liste') { Yaz @{ liste = @($liste) }; exit 0 }
  if ($null -eq $secilen) { Yaz @{ hata = '80210015' }; exit 0 }

  $aygit = $secilen.Connect()
  # 3088: kâğıt besleyicisi değil, cam.
  [void](Ayarla $aygit 3088 2)
  $sayfa = $null
  foreach ($i in $aygit.Items) { $sayfa = $i; break }
  if ($null -eq $sayfa) { Yaz @{ hata = '80210015' }; exit 0 }

  # 6146: renkli (1). Sıra önemli: çözünürlük değişince alanın birimi de değişir.
  [void](Ayarla $sayfa 6146 1)
  $dpi = 0
  foreach ($d in @([int]$env:GMID_DPI, 600, 300, 200)) {
    if ($d -gt [int]$env:GMID_DPI) { continue }
    $x = Ayarla $sayfa 6147 $d
    $y = Ayarla $sayfa 6148 $d
    if ($x -gt 0 -and $x -eq $y) { $dpi = $x }
    if ($x -eq $d -and $y -eq $d) { break }
  }
  [void](Ayarla $sayfa 6149 0)
  [void](Ayarla $sayfa 6150 0)
  if ($dpi -gt 0) {
    Boyla $sayfa 6151 ([int]([double]$env:GMID_EN / 25.4 * $dpi))
    Boyla $sayfa 6152 ([int]([double]$env:GMID_BOY / 25.4 * $dpi))
  }
  $resim = $sayfa.Transfer('{B96B3CAB-0728-11D3-9D7B-0000F81EF32E}')
  $resim.SaveFile($env:GMID_RESIM)
  Yaz @{ dpi = $dpi }
} catch {
  $e = $_.Exception
  while ($null -ne $e.InnerException) { $e = $e.InnerException }
  Yaz @{ hata = ('{0:X8}' -f $e.HResult); yazi = [string]$e.Message }
}
