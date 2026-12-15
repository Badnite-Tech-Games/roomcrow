# Roomcrow rehberi: kurulum ve yönetim

[English](GUIDE.md) · [README](../README.tr.md) · [API](API.md)

Bu rehber boş bir bilgisayardan çalışan bir kapı ekranı sistemine kadar götürür, ardından yönetim
panelinin her sayfasını anlatır. Ekran görüntülerindeki veriler örnektir.

## İçindekiler

1. [Parçalar nasıl birleşir](#1-parçalar-nasıl-birleşir)
2. [Sunucuyu kurun](#2-sunucuyu-kurun)
3. [İlk giriş ve unutulan şifre](#3-ilk-giriş-ve-unutulan-şifre)
4. [Ekran ekleme](#4-ekran-ekleme)
5. [Ekranı kiosk moduna kilitleme](#5-ekranı-kiosk-moduna-kilitleme)
6. [Yönetim paneli turu](#6-yönetim-paneli-turu)
7. [Kullanıcılar ve roller](#7-kullanıcılar-ve-roller)
8. [Entegrasyonlar](#8-entegrasyonlar)
9. [Ayarlar](#9-ayarlar)
10. [Yedekleme, güncelleme, kaldırma](#10-yedekleme-güncelleme-kaldırma)
11. [Sorun giderme](#11-sorun-giderme)

## 1. Parçalar nasıl birleşir

- **Sunucu:** küçük tek bir program (Windows, Linux, Raspberry Pi). Odaları, toplantıları ve kullanıcıları
  tutar, yönetim panelini sunar ve her ekranla konuşur. Bulut yok, lisans anahtarı yok.
- **Ekranlar:** web sayfası açabilen her tablet, telefon, mini PC ya da TV. En kolayı Android uygulamasıdır
  (`roomcrow-screen.apk`); diğer cihazlar `https://<sunucu>:8787/display` adresini açar.
- **Yönetim paneli:** aynı sunucudaki web sayfası; ağınızdaki herhangi bir tarayıcıdan kullanılır.

![Genel bakış](screenshots/tr/panel-dashboard.jpg)

## 2. Sunucuyu kurun

Ekranlarla aynı ağda, sürekli açık bir bilgisayar gerekir: Windows PC ya da sunucu, Linux makine,
Raspberry Pi 4/5 veya küçük bir sanal makine. Uygun dosyayı
[Sürümler](https://github.com/Badnite-Tech-Games/roomcrow/releases/latest) sayfasından indirin.

### Windows 10/11, Server 2016 ve üzeri

**En kolayı:** `roomcrow-windows-x64.exe` dosyasına çift tıklayın. Bir kez yönetici izni ister, Windows
hizmetini kurar ve paneli tarayıcıda tek kullanımlık kurulum koduyla birlikte açar. Kullanıcı adı ve şifre
seçin, bitti.

**Konsoldan:**

```powershell
# İndirme klasöründe, Yönetici olarak açılmış PowerShell
.\roomcrow-windows-x64.exe --install
Get-Content C:\ProgramData\Roomcrow\setup-code.txt   # tek kullanımlık kurulum kodu
```

Kurucu programı `C:\Program Files\Roomcrow` içine kopyalar, *Roomcrow* hizmetini oluşturur (otomatik
başlar, hata olursa yeniden başlar, düşük yetkili hesapla çalışır), `C:\ProgramData\Roomcrow` klasörünü
kısıtlar ve portu yalnızca özel ağlar için güvenlik duvarında açar. SmartScreen imzasız dosya için uyarırsa
*Daha fazla bilgi*, sonra *Yine de çalıştır* seçin.

### Linux (x64 veya arm64, systemd) ve Raspberry Pi

```sh
tar xzf roomcrow-linux-x64.tar.gz        # ya da roomcrow-linux-arm64.tar.gz
sudo ./roomcrow --install
sudo cat /var/lib/roomcrow/setup-code.txt
```

`/usr/local/bin/roomcrow` ve sertleştirilmiş bir systemd birimi kurulur. Günlük: `journalctl -u roomcrow -f`.
Güvenlik duvarı varsa yerel ağdan TCP 8787 ve UDP 5353'e izin verin.

### Portlar ve ağlar

| Port | Ne için |
|---|---|
| TCP 8787 (`--port`) | panel, API ve ekranların WebSocket bağlantısı (HTTPS/WSS) |
| UDP 5353 | isteğe bağlı mDNS duyurusu, yalnızca aynı VLAN |
| TCP 443, `api.open-meteo.com` (giden) | isteğe bağlı hava durumu |

Varsayılan olarak tüm özel aralıklar bağlanabilir (10/8, 172.16/12, 192.168/16, link-local, IPv6 ULA).
Değiştirmek için **Ayarlar > Ağ** ya da `--allow <CIDR>` kullanın.

## 3. İlk giriş ve unutulan şifre

1. `https://<sunucu>:8787` adresini açın. Sertifika kendinden imzalıdır, tarayıcı bir kez uyarır: devam edin
   ya da `--tls-cert` / `--tls-key` ile kendi sertifikanızı kurun.
2. İlk ziyarette panel kurulum kodunu (Windows kurucusu doldurur), kullanıcı adını (varsayılan `admin`) ve
   en az 8 karakterlik şifreyi ister. Bu ilk hesap **sahip** olur.
3. Şifre alanındaki göz simgesi yazdığınızı gösterir. **TR / EN** dil anahtarı her sayfada vardır.

![Giriş](screenshots/tr/panel-login.jpg)

**Şifrenizi mi unuttunuz?** Sunucu makinesine erişebilen herkes sıfırlayabilir. O makinede çalıştırın:

```sh
roomcrow --reset-password            # ilk sahip hesabı
roomcrow --reset-password ayse       # belirli bir kullanıcı
```

Windows'ta `C:\Program Files\Roomcrow` içinde Yönetici PowerShell kullanın (`--data-dir C:\ProgramData\Roomcrow` ekleyin).
Linux'ta `sudo roomcrow --reset-password --data-dir /var/lib/roomcrow`.
Komut yeni rastgele bir şifre yazar, o kullanıcıyı her yerden çıkarır ve sıfırlamayı kayıtlara işler.
Girdikten sonra şifreyi hemen değiştirin (sol alttaki anahtar simgesi).

## 4. Ekran ekleme

1. **Android:** `roomcrow-screen.apk` dosyasını kurup açın, sunucunuza dokunun (ağda kendiliğinden bulunur
   ya da adresi yazın). Sertifika parmak izini bir kez onaylayın. Diğer cihazlar:
   `https://<sunucu>:8787/display` adresini açın.
2. Ekran 6 haneli bir kod gösterir ve panelde **Ekranlar** altında *bekliyor* olarak görünür.
3. **Eşleşme her zaman sizin onayınızı ister.** Bir oda seçip **Ekle**'ye basın. Onaylanmamış ekran hiçbir
   veri almaz.

![Ekranlar](screenshots/tr/panel-screens.jpg)

### Linux ve Windows bilgisayarları ekran yapmak

Chromium, Google Chrome ya da Microsoft Edge olan her bilgisayar yönetilen bir kapı ekranı olabilir. Roomcrow
programını (sunucuyla aynı dosya) oraya kopyalayın ve ekranda oturum açmış kullanıcıyla çalıştırın:

```sh
roomcrow --screen <sunucu> --pin <PARMAK_IZI> --autostart                     # Linux
roomcrow-windows-x64.exe --screen <sunucu> --pin <PARMAK_IZI> --autostart     # Windows
```

Sunucunuz ve parmak izinizle hazır satır **Ayarlar > Ağ > Linux ve Windows ekranları** altındadır (tıklayınca
kopyalanır). Yaptıkları:

- `https://<sunucu>:8787/display` adresini kendi tarayıcı profiliyle, tam ekran kiosk modunda açar;
- **yalnız** verdiğiniz parmak izine sahip sertifikaya güvenir (uyarı çıkmaz, başka sertifika kabul edilmez);
  parmak izi ilk çalıştırmada zorunludur, böylece ağda kendini sunucu gibi gösteren biri ekranı ele geçiremez;
- tarayıcı kapanır ya da çökerse yeniden açar;
- panel komutlarını uygular (aşağıda); `--autostart` oturum açılışında başlatır (Windows'ta Zamanlanmış Görev,
  Linux masaüstünde XDG autostart).

Masaüstü olmayan Linux: `cage` ve Chromium kurun; `roomcrow --screen` tarayıcıyı Cage içinde açar. Kiosk
kullanıcısının systemd hizmetinden ya da konsol otomatik girişinden çalıştırın. Kendi ayarları
`%LOCALAPPDATA%\Roomcrow\screen` (Windows) ya da `~/.local/share/roomcrow-screen` altındadır.

**Düz tarayıcı** (uygulama ya da `--screen` olmadan) da çalışır: `https://<sunucu>:8787/display` adresini açın.
Uzaktan yalnız yenilenebilir, uyutulup uyandırılabilir.

### Uzaktan yönetim

Bir ekrana tıklayınca sistemini (Android/Linux/Windows sürümü, uygulama sürümü, model, IP adresi, pil,
gecikme, açık kalma süresi) görür ve yönetirsiniz:

| İşlem | Android uygulaması | `--screen` (Linux/Windows) | Düz tarayıcı |
|---|---|---|---|
| Yeniden adlandırma, odaya taşıma, duyuru, eşleştirmeyi kaldırma | var | var | var |
| Yenile, önbelleği temizle, uyut, uyandır | var | var | var |
| **Ekran görüntüsü** (panelde gösterilir) | var | var (Linux: `grim` ya da ImageMagick `import`) | yok |
| **Uygulamayı yeniden başlat** | var | tarayıcıyı yeniden açar | sayfayı yeniler |
| **Cihazı yeniden başlat** | yalnız cihaz sahibi modunda | var (Linux: `systemctl reboot` izni gerekir) | yok |
| Ses, sessiz, parlaklık | var | var (Linux: `wpctl`/`pactl`/`amixer`, `brightnessctl`/`ddcutil`; Windows: parlaklık yalnız dahili ekranda) | yok |
| **Kiosktan çık** | var | *Uygulamayı yeniden başlat*a kadar tarayıcıyı kapatır | yok |

Ekran görüntüleri yalnız sunucu belleğinde tutulur (her ekran için en yenisi) ve *ekranlar* yetkisi ister.
Her komut etkinlik kaydına yazılır. Silinen ekranın oturumu hemen kapanır.

## 5. Ekranı kiosk moduna kilitleme

- **Android uygulaması:** ilk eşleşmeden sonra uygulama kendini kilitler (lock task). Ek kurulum olmadan
  Android bir kez *Uygulama sabitlendi* uyarısı gösterir; geri + son uygulamalar ile çıkılabilir. Tam kilit için
  uygulamayı, hesapsız ve yeni sıfırlanmış bir cihazda *cihaz sahibi* yapın:
  `adb shell dpm set-device-owner tech.badnite.roomcrow/.AdminReceiver`. Bundan sonra sistem çubukları,
  kilit ekranı ve gizli çıkış dışında çıkış yolu kalmaz.
- **Kiosk PIN'i:** tüm ekranlar için tek PIN, panelde **Ayarlar > Güvenlik > Kiosk PIN** altında ayarlanır.
  **Varsayılan PIN `1234`'tür; kurulumdan hemen sonra değiştirin.** Varsayılan kullanıldıkça panel uyarır. Yeni
  PIN çevrimiçi ekranlara saniyeler içinde ulaşır; Android PIN'i çevrimdışı da doğrular (ekranın aldığı son
  PIN geçerlidir).
- **Android'de kiosktan çıkış:** ekranın sol üst köşesine **5 saniye içinde 7 kez** dokunun, kiosk PIN'ini
  girin, sonra *Ayarlar > Exit kiosk*. Ayarlarda *Remove device-owner lock* (cihaz sahibi kilidini kaldır) da
  vardır. Elle: `adb shell dpm remove-active-admin tech.badnite.roomcrow/.AdminReceiver`.
- **`--screen` bilgisayarda kiosktan çıkış:** sol üst köşeye aynı 7 dokunuş (ya da tıklama) ekran bilgisini
  açar; kiosk PIN'ini girip *Kiosktan çık*'a basın: tarayıcı kapanır, masaüstü serbest kalır. Paneldeki
  *Uygulamayı yeniden başlat* geri getirir. Beş dakikada beş yanlış PIN alanı bir süre kilitler.
- **Panelden:** ekran sayfasındaki *Kiosktan çık* aynısını uzaktan, PIN'siz yapar (*ekranlar* yetkisi ister,
  kaydedilir).
- **Düz tarayıcı kioskları** (Edge `--kiosk`, Cage içinde Chromium) tarayıcının ya da sistemin kendi yoluyla
  kapatılır (Alt+F4, Ctrl+Alt+Del); `roomcrow --screen` tercih edin.
- **Ekrandan yapılan işlemler** (rezervasyon, toplantıyı erken bitirme) yönetici parolası isteyebilir:
  **Ayarlar > Güvenlik > Ekrandan işlem için yönetici parolası iste**.

![Android uygulaması](screenshots/apk-setup.png)
![Çevrimdışı sayfa](screenshots/apk-offline.png)

## 6. Yönetim paneli turu

### Genel bakış

Şimdi odalar (müsait ya da dolu, kalan süre, sıradaki toplantı, çalışma günü doluluğu), saat saat
toplantı yoğunluğu, sıradaki toplantılar ve ekran filosu (işletim sistemi ve uygulama sürümüne göre).
Sorunlar (çevrimdışı, düşük pil, eski sürüm) işaretlenir.

### Program

![Hafta](screenshots/tr/panel-schedule-week.jpg)

Gün, Hafta, Ay, Yıl ve Ajanda görünümleri; önceki / sonraki / bugün, tarih seçici ve ok tuşları. Odaya
göre süzün, başlığa göre arayın, doluluk şeridini okuyun (toplantı, rezerve saat, en yoğun oda ve saat).
Gün görünümünde boş şeritte sürükleyerek, diğerlerinde güne tıklayarak rezervasyon yapın. Yıl görünümü
bir ısı haritasıdır.

### Odalar

![Odalar](screenshots/tr/panel-rooms.jpg)

Ad, kapasite, kat ya da bina. **Yön tabelası** kapı ekranına havalimanı tarzı oklu işaretler ekler
(çıkış, asansör, tuvalet, resepsiyon...). **Varsayılan duyurular** odadaki her toplantıya uygulanır.
**Görünüm** bir odanın genel kapı ekranı tasarımını değiştirmesini sağlar.

### Toplantılar: konuşmacılar, duyurular, gizlilik derecesi

Bir toplantıyı açıp şunları ayarlayın:

- **Akış:** her biri başlangıç ve bitiş saatli konuşmalar, molalar ve ikramlar; konuşmanın konuşmacısı ve
  konusu olur. Kapı ekranı toplantı süresi boyunca bir kuşak, o anki maddeyi ve bitişine kalan süreyi,
  sıradakini gösterir ("Sırada: Mola 12:06, 5 dk sonra"). *+ Konuşmacı*, *Mola* ya da *İkram* ile satır
  ekleyin; kendi duyurularınız dahil her duyuru bir satır olabilir.
- **Konuşmacılar:** kapı ekranında görünen adlar.
- **Duyurular, tek tıkla:** Wi-Fi bilgisi, ikram saati, mola, telefon yasak, kayıt yasak, fotoğraf yasak,
  sessizlik, rahatsız etmeyin, kapı kapalı, görüntülü görüşme sürüyor, simultane çeviri, kimlik kontrolü,
  masa boş kalsın, temizlik ve daha fazlası. Zamanlı olanlar (ikram, mola, temizlik, hazırlık) saat sorar.
- **Gizlilik derecesi:** kapı ekranının üstünde ve altında renkli bir işaret şeridi. Türkçe arayüz Türkiye
  için devlet işaretlerini sunar (TASNİF DIŞI, HİZMETE ÖZEL, ÖZEL, GİZLİ, ÇOK GİZLİ), İngilizce arayüz
  dünya geneli işaretleri sunar (UNCLASSIFIED, OFFICIAL, RESTRICTED, CONFIDENTIAL, SECRET, TOP SECRET);
  NATO ve şirket içi işaretler ikisinde de vardır. Gizlilik dereceli ya da *özel* toplantı başlığını ve
  düzenleyenini kapıda gizler.
- **Program:** durumun yanında gösterilen isteğe bağlı zaman çizelgesi.

**Kendi duyuru ve yön işaretleriniz.** Hazır listede olmayanları (*Bisiklet park etmeyin*, *Laboratuvar*,
*B salonu*) **Ayarlar > Kapı ekranları > Özel duyurular / Özel yön işaretleri** altında ekleyin: ikon
kütüphanesinden ikon seçin (İngilizce adla arayın: phone, car, coffee…), metni Türkçe ve/veya İngilizce yazın,
duyurular için renk seçin (bilgi, olumlu, uyarı, yasak, nötr). Sonra tüm duyuru seçicilerde ve odanın yön
işareti düzenleyicisinde görünürler. Duyuru seçicideki *Yeni duyuru* ya da yön işareti düzenleyicisindeki
*Yeni işaret* ile o anda da ekleyebilirsiniz. Silineni kapılardan da kalkar. Kapı ekranlarınız dil
değiştiriyorsa iki dili de yazın: tek dilde yazılan metin her iki dilde de o haliyle görünür.

**Misafir Wi-Fi** kapı ekranının yan sütununda (geri sayımın altında) QR kodlu bir kart olarak görünür; diğer
duyurular derli toplu tek satırda kalır. Varsayılan ağın yanında **Ayarlar > Misafir Wi-Fi > Diğer misafir
ağları** altında 10 ağ daha tutabilirsiniz (etkinlik ağı, iş ortağı ağı…). Toplantıda *Wi-Fi bilgisi*
duyurusu seçiliyse ağını toplantıda seçin; o kapı varsayılan yerine o ağı gösterir.

### Kapı ekranı görünümü

**Ayarlar > Kapı ekranları** (genel) ya da odanın **Görünüm** bölümü (oda bazında): renkler, yerleşim
(klasik, ortalı, sade, bölünmüş), yazı tipi ve boyutu, 12/24 saat, hangi öğelerin görüneceği, durum
sözcükleri ve arka plan rengi, **görseli ya da videosu** (25 MB'a kadar MP4/WebM, sessiz ve döngülü).

![Kapı ekranı: toplantı sürüyor](screenshots/tr/door-busy.jpg)
![Gizlilik dereceli toplantı](screenshots/tr/door-classified.jpg)
![Müsait oda](screenshots/tr/door-free.jpg)

### Kayıtlar

![Kayıtlar](screenshots/tr/panel-activity-log.jpg)

Kim, ne zaman, hangi adresten ne yaptı. Döneme, düzeye, kategoriye, kişiye, işleme ya da adrese göre süzün,
serbest metin arayın, bir satırı açıp ayrıntıya bakın ve sonucu CSV olarak indirin. Kayıtlar varsayılan
olarak 90 gün saklanır (**Ayarlar > Veri**).

## 7. Kullanıcılar ve roller

![Kullanıcılar](screenshots/tr/panel-users.jpg)

Herkes kendi hesabıyla girer. Beş rol:

| Rol | Yapabilecekleri |
|---|---|
| Sahip | Her şey, yöneticileri ve sahipleri yönetmek dahil |
| Yönetici | Sahip ve yöneticileri yönetmek dışında her şey |
| Resepsiyon | Toplantı ekler, düzenler, siler; her şeyi okur |
| Teknisyen | Ekranları eşleştirir ve yönetir, kayıtları okur |
| İzleyici | Yalnızca okur |

Son etkin sahip silinemez ya da düşürülemez, kimse kendi rolünü değiştiremez, şifre ya da rol değişince o
kullanıcının oturumları kapanır. Kapı ekranındaki değişikliklerin kilidini yalnızca sahipler ve yöneticiler açabilir.

## 8. Entegrasyonlar

![Entegrasyonlar](screenshots/tr/panel-integrations.jpg)

| Entegrasyon | Ne yapar |
|---|---|
| **Takvim bağlantısı (ICS)** | Outlook, Google ya da herhangi bir `.ics` takvimini bir odaya bağlar; toplantılar kapı ekranında görünür |
| **E-posta ile rezervasyon** | Odaya bir e-posta adresi verin; ona gönderilen davet rezervasyona dönüşür, yanıtlar onaylar ya da reddeder. Yalnızca SPF/DKIM kontrolünü geçen göndericiler (ya da izinli alan adları) dikkate alınır |
| **Giden e-posta** | Onay ve bildirimler için SMTP sunucusu |
| **Web kancaları** | Slack, Teams veya kendi sisteminize imzalı (HMAC) olaylar: rezervasyon oluştu/iptal, toplantı başladı/bitti, oda dolu/boş |
| **API anahtarları** | Başka bir sistemin odaları okumasına ve rezervasyon yapmasına izin verir (`/api/v1`, bkz. [API.md](API.md)) |
| **CSV** | Toplantıları Excel'den içe, Excel'e dışa aktarır |

Giden bağlantılar loopback ve link-local adreslere gidemez; özel ağ adreslerine izin vardır.

## 9. Ayarlar

![Ayarlar](screenshots/tr/panel-settings-network.jpg)

- **Genel:** dil, şirket adı ve logo, saat dilimi, tarih ve saat biçimi, hafta başlangıcı, hava durumu şehri.
- **Ağ:** Linux ve Windows ekranlar için komut satırı, **dinleme adresi** (sunucunun hangi IP/arayüzden bağlantı kabul edeceği), izinli istemci ağları,
  HTTPS durumu ve ekran adresi. Değişiklik hizmet yeniden başlayınca uygulanır; seçilen adres bağlanamazsa
  sunucu varsayılana döner, böylece kendinizi dışarıda bırakmazsınız.
- **Güvenlik:** kiosk PIN'i (varsayılan `1234`), kapı ekranında yönetici parolası isteme, oturum süresi (giriş denemeleri adres başına
  sınırlanır).
- **Misafir Wi-Fi:** ağ adı ve parola, isteğe bağlı olarak kapı ekranlarında gösterilir; toplantıların
  seçebileceği diğer ağlar.
- **Kapı ekranları:** varsayılanlar (dil, duyurular, hızlı rezervasyon süresi, çalışma saatleri), özel duyurular
  ve yön işaretleri.
- **Bildirim / e-posta:** Entegrasyonlar sayfasına yönlendirir.
- **Veri:** yedek indirme, kayıt ve eski toplantıların saklama süresi.
- **Hakkında:** sürüm, veri klasörü, çalışma süresi, veritabanı boyutu, TLS parmak izi.

## 10. Yedekleme, güncelleme, kaldırma

- **Yedek:** *Ayarlar > Veri > Yedeği indir* tutarlı bir SQLite anlık görüntüsü verir (parola özetleri içerir,
  gizli tutun). Ya da hizmet durmuşken veri klasörünü kopyalayın.
- **Güncelleme:** yeni kurucuyu çalıştırın ya da `roomcrow --install` komutunu yeniden verin; veriler ve ayarlar
  korunur, veritabanı kendiliğinden güncellenir.
- **Kaldırma:** `roomcrow --uninstall` (veriler kalır).

## 11. Sorun giderme

| Sorun | Neye bakılır |
|---|---|
| Tarayıcı sertifika için uyarıyor | Kendinden imzalı sertifikada beklenir; kiosklarda parmak izini sabitleyin ya da `--tls-cert` kullanın |
| Ekran *Sunucuya ulaşılamıyor* diyor | Sunucu çalışıyor mu? Ekranla sunucu arasında 8787 açık mı? Uygulama 5 saniyede bir dener |
| Ekran listede yok | Sunucunun izin verdiği bir ağda olmalı (Ayarlar > Ağ); adresi elle deneyin |
| Android uygulaması *Uygulama sabitlendi* diyor | Cihaz sahibi olmadan normaldir; bkz. [kiosk kilidi](#5-ekranı-kiosk-moduna-kilitleme) |
| Çentik ya da kamera deliği yazıyı kapatıyor | Uygulamayı güncelleyin, ekranı yenileyin |
| Android uygulaması yeniden kurulunca açılmıyor ("Lock Task Mode violation") | Eski uygulama sabitliyken kaldırılmış. `adb shell am task lock stop` çalıştırın ya da cihazı yeniden başlatın. Kaldırmadan önce kiosktan çıkın |
| Kiosk PIN'ini unuttunuz | Panelden yenisini verin (Ayarlar > Güvenlik); çevrimiçi ekranlar hemen alır |
| Ekran görüntüsü / yeniden başlatma düğmeleri gri | Ekran düz tarayıcı: Android uygulamasını ya da `roomcrow --screen` kullanın |
| `--screen` sertifika uyuşmuyor diyor | Parmak izi yanlış ya da o adreste başka makine yanıt veriyor; satırı Ayarlar > Ağ'dan yeniden kopyalayın |
| `--screen` Linux'ta yeniden başlatmıyor | Kullanıcıya `systemctl reboot` (polkit) ya da `sudo -n /sbin/reboot` izni verin |
| Panelden dışarıda kaldınız | Sunucuda `roomcrow --reset-password` |
| Sunucu seçilen adreste başlamıyor | Varsayılana döner; günlükte *server.bind_fallback* kaydına bakın |
