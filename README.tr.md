<p align="center"><img src="assets/roomcrow.svg" width="96" alt="Roomcrow logosu"></p>
<h1 align="center">Roomcrow</h1>
<p align="center"><a href="https://github.com/Badnite-Tech-Games/roomcrow/releases/latest"><img src="https://img.shields.io/github/v/release/Badnite-Tech-Games/roomcrow?label=s%C3%BCr%C3%BCm" alt=""></a> <a href="https://github.com/Badnite-Tech-Games/roomcrow/actions/workflows/ci.yml"><img src="https://github.com/Badnite-Tech-Games/roomcrow/actions/workflows/ci.yml/badge.svg" alt=""></a> <a href="LICENSE"><img src="https://img.shields.io/badge/lisans-MIT-blue" alt=""></a> <a href="https://github.com/Badnite-Tech-Games/roomcrow/releases"><img src="https://img.shields.io/github/downloads/Badnite-Tech-Games/roomcrow/total?label=indirme&color=2ea44f" alt="İndirme"></a> <img src="https://img.shields.io/badge/sunucu-Windows%20%7C%20Linux-555" alt=""> <img src="https://img.shields.io/badge/Rust-axum-b7410e" alt=""></p>
<p align="center">Kendi ağınızda çalışan toplantı odası kapı ekranları. Tek küçük sunucu, ekran olarak herhangi bir eski tablet;<br>bulut yok, lisans anahtarı yok, ekran başına ücret yok. Ücretsiz ve açık kaynak, <a href="https://badnite.tech/software/tr/">badnite.tech</a> tarafından.</p>
<p align="center"><a href="https://github.com/Badnite-Tech-Games/roomcrow/releases/latest"><b>İndir</b></a> · <a href="https://badnite.tech/software/tr/#roomcrow">Web sitesi</a> · <a href="README.md">English</a></p>

![Kapı ekranı: oda dolu, kalan süre, sıradaki toplantı](docs/screenshots/tr/door-busy.jpg)

## Ne işe yarar

1.1 ile yeni: konuşmacı, mola ve ikram saatleriyle toplantı akışı (kapıda geri sayımlı kuşak), toplantıya göre seçilen birden fazla misafir Wi-Fi ağı, seçicilerden anında yeni duyuru ve yön işareti. 1.0 ile gelenler: Android, Linux ve Windows ekranlar için uzaktan yönetim (ekran görüntüsü, yeniden başlatma, uygulamayı yeniden açma, ses, parlaklık, kiosktan çıkış), her bilgisayarı yönetilen kapı ekranına çeviren `roomcrow --screen`, panelden değişen kiosk PIN, ikon kütüphanesiyle kendi duyuru ve yön işaretleriniz, daha derli toplu Wi-Fi kartı. 0.3 ile gelenler: kullanıcılar ve roller, program görünümleri (gün–yıl), süzülebilir kayıtlar, entegrasyonlar (takvim bağlantısı, e-posta ile rezervasyon, web kancaları, API anahtarları, CSV), tek tıkla kapı duyuruları, konuşmacı ve gündem, yön tabelası, gizlilik dereceleri, video arka plan, Android kiosk kilidi, şifre sıfırlama.

Her toplantı odasının kapısındaki tablet, koridorun öbür ucundan okunacak şekilde odanın
**müsait** (yeşil), **birazdan dolu** (turuncu, 15 dakika içinde) ya da **dolu** (kırmızı)
olduğunu, kalan süreyi ve sıradaki toplantıyı gösterir. Kapıdan 15–60 dakikalık hızlı rezervasyon
yapılabilir, süren toplantı erken bitirilebilir. Her şey tek bir web panelinden yönetilir.

**Kapı ekranı**
- Durum rengi, toplantı adı, saat aralığı, düzenleyen, geri sayım halkası, gün zaman çizelgesi
- Üst şeritte şirket logosu, oda adı ve kapasitesi, hava durumu, tarih ve saat
- Toplantıya göre isteğe bağlı: toplantıyı yapan firmanın logosu ve saatleriyle konuşma, mola ve
  ikramlardan oluşan bir **akış**; kapıdaki kuşak o anki maddeyi, bitişine kalan süreyi ve sıradakini
  gösterir
- Tek dokunuşla duyurular (telefon yasak, ikram 12:30, simultane çeviri…), ikon kütüphanesiyle kendi
  duyuru ve yön işaretleriniz, yön okları, gizlilik dereceleri
- QR kartlı misafir Wi-Fi; birden fazla ağ, toplantıya göre seçilir
- **Kendi görünümünüz**: durum renkleri, ışıltılı ya da düz zemin, arka plan fotoğrafı ve her
  widget (saat, tarih, hava durumu, kapasite, zaman çizelgesi, sıradaki toplantılar, alt bilgi)
  ayrı ayrı açılıp kapanır; tüm odalar için bir kez ya da odaya özel
- Kapıdan hızlı rezervasyon ve *erken bitir*
- Ağ koptuğunda bildiği son programı göstermeye devam eder
- Dikey ve yatay; 7 inç tabletten televizyona kadar

**Yönetim paneli**
- Her ekranın canlı küçük önizlemesi, kapıdaki ekranla aynı veriden çizilir
- Odalar ve yerleşik takvim
- 6 haneli kodla ya da telefonla QR okutarak eşleştirme
- **Uzaktan yönetim**: her ekranda yenile, önbelleği temizle, uyut, uyandır ve duyuru;
  Android, Linux ve Windows ekranlarda ekran görüntüsü, yeniden başlatma, ses, parlaklık ve kiosktan çıkış
- **Durum panosu**: her ekranın çevrimiçi/çevrimdışı durumu, gecikmesi, açık kalma süresi, pili,
  belleği, çözünürlüğü, sürümü ve son betik hatası; sorunlular işaretlenir
- **Denetim kaydı**: kim, ne zaman, hangi adresten, ne yaptı; filtreli, 90 gün saklanır
- **Kendi markanız**: şirket adınız ve logonuz kapı ekranlarında, giriş sayfasında ve panelde
- **Türkçe ve İngilizce**: panel tarayıcının dilini izler, kapı ekranları panelde seçtiğiniz dili

**Güvenlik**
- Varsayılan olarak her yerde HTTPS ve WSS; ekranlar sunucu sertifikasını sabitler (pinning)
- Yalnız özel ağlar bağlanabilir (ayarlanabilir); kimlik doğrulamasız her uçta hız sınırı
- Argon2 yönetici şifresi, tek kullanımlık kurulum kodu, karma (hash) olarak saklanan oturum
  ve cihaz anahtarları
- Sıkı güvenlik başlıkları, sıkılaştırılmış Windows servisi ve systemd birimi

**Hafif**
- İçinde web arayüzü gömülü, yaklaşık 6 MB tek bir çalıştırılabilir dosya; SQLite, veritabanı
  sunucusu yok
- Kapı ekranı sıkıştırılmış hâliyle yaklaşık 30 KB JavaScript; Android 7 tabletlerde çalışır

## Ekran görüntüleri

| Kapı ekranı: dolu | Gizlilik dereceli toplantı |
|---|---|
| ![Kapı ekranı: dolu](docs/screenshots/tr/door-busy.jpg) | ![Gizlilik dereceli toplantı](docs/screenshots/tr/door-classified.jpg) |

| Kapı ekranı: müsait | Genel bakış |
|---|---|
| ![Kapı ekranı: müsait](docs/screenshots/tr/door-free.jpg) | ![Genel bakış](docs/screenshots/tr/panel-dashboard.jpg) |

| Program: hafta | Program: ay |
|---|---|
| ![Program: hafta](docs/screenshots/tr/panel-schedule-week.jpg) | ![Program: ay](docs/screenshots/tr/panel-schedule-month.jpg) |

| Toplantı: konuşmacı, duyuru | Ekranlar |
|---|---|
| ![Toplantı: konuşmacı, duyuru](docs/screenshots/tr/panel-event-editor.jpg) | ![Ekranlar](docs/screenshots/tr/panel-screens.jpg) |

| Odalar, yön tabelası | Kayıtlar |
|---|---|
| ![Odalar, yön tabelası](docs/screenshots/tr/panel-rooms.jpg) | ![Kayıtlar](docs/screenshots/tr/panel-activity-log.jpg) |

| Entegrasyonlar | Kullanıcılar ve roller |
|---|---|
| ![Entegrasyonlar](docs/screenshots/tr/panel-integrations.jpg) | ![Kullanıcılar ve roller](docs/screenshots/tr/panel-users.jpg) |

| Ayarlar: ağ | Giriş |
|---|---|
| ![Ayarlar: ağ](docs/screenshots/tr/panel-settings-network.jpg) | ![Giriş](docs/screenshots/tr/panel-login.jpg) |

<p align="center"><img src="docs/screenshots/apk-setup.png" width="220" alt="Android"> <img src="docs/screenshots/apk-offline.png" width="220" alt="Android"></p>

Veriler örnektir. Ayrıntılı rehberler: [Kurulum ve yönetici rehberi](docs/GUIDE.tr.md) · [English guide](docs/GUIDE.md) · [API](docs/API.md).

## Kurulum

Ekranlarla aynı ağda sürekli açık bir bilgisayar yeterli: Windows PC ya da sunucu, Linux makine,
Raspberry Pi 4/5 ya da küçük bir sanal makine. Uygun dosyayı
[Sürümler](https://github.com/Badnite-Tech-Games/roomcrow/releases/latest) sayfasından indirin.

### Windows 10 / 11 / Server 2016 ve sonrası

**En kolayı:** `roomcrow-windows-x64.exe` dosyasını indirip çift tıklayın. Bir kez yönetici izni ister,
hizmeti kurar ve paneli tarayıcıda açar. Tarayıcı kurulum koduyla birlikte açılır: yönetici şifresini seçin, bitti.

**Konsoldan** (aynı sonuç, seçeneklerle):

1. `roomcrow-windows-x64.exe` dosyasını indirin.
2. İndirme klasöründe **Yönetici olarak PowerShell** açıp çalıştırın:
   ```powershell
   .\roomcrow-windows-x64.exe --install
   ```
   Program `C:\Program Files\Roomcrow` altına kopyalanır, **Roomcrow** servisi kurulur
   (otomatik başlar, çökerse yeniden başlar, düşük yetkili *LocalService* hesabıyla çalışır),
   `C:\ProgramData\Roomcrow` klasörü yalnız SYSTEM, Yöneticiler ve servise açık bırakılır,
   Windows Güvenlik Duvarı'nda port yalnız özel ağlara (ya da `--allow` listenize) açılır; bkz. [Ağ ve portlar](#ağ-ve-portlar).
3. Tek kullanımlık kurulum kodunu okuyun:
   ```powershell
   Get-Content C:\ProgramData\Roomcrow\setup-code.txt
   ```

Dosya kod imzalı değil; SmartScreen sorarsa *Ek bilgi*, ardından *Yine de çalıştır* seçin.

### Linux (x64 ya da arm64, systemd)

```sh
tar xzf roomcrow-linux-x64.tar.gz        # ya da roomcrow-linux-arm64.tar.gz
sudo ./roomcrow --install
sudo cat /var/lib/roomcrow/setup-code.txt
```

Kurulum programı `/usr/local/bin/roomcrow` konumuna kopyalar ve sıkılaştırılmış bir systemd
birimi yazar (geçici yetkisiz kullanıcı, salt okunur sistem, yetki (capability) yok, sistem
çağrısı filtresi). Günlük: `journalctl -u roomcrow -f`. Güvenlik duvarı kullanıyorsanız yerel
ağdan TCP 8787 ve UDP 5353'e izin verin.

### İlk açılış

1. Tarayıcıda `https://<sunucu>:8787` adresini açın. Sertifika kendinden imzalı olduğu için
   tarayıcı bir kez uyarır; devam edin ya da kendi sertifikanızı kullanın
   ([Güvenlik](#güvenlik)).
2. Kurulum kodunu girip en az 8 karakterli bir yönetici şifresi belirleyin.
3. **Ayarlar**: dil, şirket adı, logo, hava durumu için şehir. Ad ve logo ekranlarda, giriş
   sayfasında ve panelde Roomcrow'un yerine geçer; **Hakkında** bölümü sürümü ve projeyi her
   zaman gösterir.
4. **Odalar**: odaları ve toplantıları ekleyin.

### Ekran ekleme

1. **Android tablet:** [son sürümden](https://github.com/Badnite-Tech-Games/roomcrow/releases/latest) `roomcrow-screen.apk` dosyasını kurun
   ([android/README.md](android/README.md)). Sunucuyu ağda kendisi bulur, sertifikasını sabitler ve tam ekran çalışır.
   **Diğer cihazlar:** `https://<sunucu>:8787/display` adresini açın.
2. Ekran 6 haneli kodu gösterir ve panelde **Ekranlar** altında hemen belirir. Odayı seçip **Ekle**'ye basın.
   Yazmak gerekmez. (QR kodu telefonla okumak ya da kodu yazmak hâlâ çalışır.)

**Linux ya da Windows bilgisayarı ekran yapmak:** Roomcrow programını o bilgisayara kopyalayıp
**Ayarlar > Ağ > Linux ve Windows ekranları** altındaki satırı çalıştırın, örneğin:
```sh
roomcrow --screen 192.168.1.10 --pin <PARMAK_IZI> --autostart
```
Kapı sayfasını Chromium, Chrome ya da Edge'de kiosk modunda açar (masaüstü olmayan Linux'ta Cage altında),
yalnız sizin sunucunuzun sertifikasına güvenir, tarayıcı kapanırsa yeniden açar ve panel komutlarını uygular.
Ayrıntı: [rehber](docs/GUIDE.tr.md#4-ekran-ekleme).

### Program, katlar, tekrarlar

**Program** sayfası tüm odaları tek günde gösterir. Boş bir aralığa tıklayıp rezervasyon yapın
(başlık, süre, isteğe bağlı günlük ya da haftalık tekrar); toplantıya tıklayıp düzenleyin.
Odalara kat ya da bina verirseniz gruplanır.

### Ağ ve portlar

Ekranlar ve yöneticiler sunucudan farklı VLAN'larda olabilir; hiçbir şey aynı yayın alanını
gerektirmez.

| Port | Yön | Ne için |
|---|---|---|
| TCP 8787 (`--port`) | gelen; ekran ve yönetici VLAN'larından | panel, API ve ekranların WebSocket bağlantısı (HTTPS ve WSS) |
| UDP 5353 | gelen; yalnız aynı VLAN | isteğe bağlı mDNS duyurusu; yönlendiriciler bunu geçirmez, başka VLAN'daki ekran adresi doğrudan açar |
| TCP 443 | giden; `api.open-meteo.com` ve `geocoding-api.open-meteo.com` | isteğe bağlı hava durumu |

- Sunucu varsayılan olarak tüm özel ağları kabul eder: 10.0.0.0/8, 172.16.0.0/12,
  192.168.0.0/16 ve IPv6 karşılıkları. Yönlendirilen VLAN'lar ek ayarsız çalışır. Windows
  kurulumu güvenlik duvarını da aynı aralıklara açar.
- Başka aralıklar (örneğin 100.64.0.0/10 üzerindeki bir VPN) için `--allow` kullanın, her ağ
  için bir kez. Bu liste varsayılanların yerine geçer; bağlanacak her aralığı yazın.
- Başka VLAN'daki tablette `https://<sunucu-ip>:8787/display` adresini açın ya da sunucuya bir
  DNS adı verin. VLAN'lar arası güvenlik duvarında yalnız sunucuya giden TCP 8787 açık olmalı.

### Kaldırma

Yönetici olarak ya da `sudo` ile `roomcrow --uninstall`. Veriler silinmez.

### Seçenekler

| Parametre | Ortam değişkeni | Varsayılan | |
|---|---|---|---|
| `--port` | `ROOMCROW_PORT` | `8787` | Panel, API ve WebSocket için HTTPS portu |
| `--data-dir` | `ROOMCROW_DATA` | `.` | Veritabanı, TLS anahtarı, kurulum kodu, günlük |
| `--allow <CIDR>` | | özel ağlar | Bağlanabilecek ağlar; birden fazla verilebilir |
| `--tls-cert`, `--tls-key` | | kendinden imzalı | Kurum CA'nızdan PEM sertifika ve anahtar |
| `--no-tls` | | kapalı | Yalnız 127.0.0.1'de düz HTTP; aynı makinedeki TLS ters vekili için |
| `--bind <ADRES>` | `ROOMCROW_BIND` | ayar | Dinleme adresi; Ayarlar'daki seçimi geçersiz kılar |
| `--reset-password [KULLANICI]` | | | Sahibe (ya da KULLANICI'ya) yeni rastgele şifre verir, tüm oturumları kapatır |
| `--no-mdns` | | kapalı | Sunucuyu ağda duyurma |
| `--log` | `ROOMCROW_LOG` | `info` | `error`, `warn`, `info` ya da `debug` |
| `--install`, `--uninstall` | | | Windows servisi ya da systemd birimi |
| `--screen <SUNUCU>` | | | Sunucu değil kapı ekranı olarak çalış (`--pin`, `--autostart` ile) |

`--install` ile birlikte verilen seçenekler servise kaydedilir.

## Güvenlik

**Şifreleme.** Panel de ekranlar da her bağlantıda TLS 1.3 kullanır (en az TLS 1.2). Sunucu ilk
açılışta veri klasöründe bir ECDSA P-256 anahtarı üretir ve her açılışta host adları ile güncel
IP adresleri için kendine sertifika düzenler. Anahtar, dolayısıyla sertifika parmak izi (SPKI
pin) hiç değişmez. Parmak izi panelde görünür ve mDNS kaydında yayınlanır. Kiosklar bu parmak
iziyle başlatılır; yalnız bu sunucuya güvenir, ağdaki başka hiçbir şeye güvenmez. Kullanıcılara
tarayıcı uyarısı çıkmasın istiyorsanız kurum CA'nızdan aldığınız sertifikayı `--tls-cert` ve
`--tls-key` ile verin; HSTS de açılır.

**Kim bağlanabilir.** Özel adres aralıkları (10/8, 172.16/12, 192.168/16, link-local, IPv6 ULA)
dışından gelen istekler her şeyden önce reddedilir ve denetim kaydına yazılır. `--allow
10.20.0.0/16` ile daha da daraltabilirsiniz. Windows kurulumu güvenlik duvarı kuralını da aynı
ağlarla sınırlar.

**Tahmin ve boğma saldırıları.** Giriş ve kurulum: adres başına 5 dakikada 10 deneme, her yanlış
şifrede bekletme. Ekran kaydı: 10 dakikada 10. WebSocket bağlantısı: dakikada 30. Ekran 10 saniye
içinde kimliğini doğrulamak zorunda; iletileri en fazla 4 KB. İstekler 30 saniyede zaman aşımına
uğrar, gövde sınırı 1 MB.

**Gizli bilgiler.** Yönetici şifresi Argon2 karması olarak saklanır. Oturum ve cihaz anahtarları
256 bitlik rastgele değerlerdir, yalnız SHA-256 karmaları saklanır. Oturum çerezi `HttpOnly`,
`SameSite=Strict` ve `Secure`. Cihaz anahtarı URL'de değil, ilk WebSocket çerçevesinde gider.
Kurulum kodu yalnız sahibinin okuyabildiği bir dosyaya yazılır ve kurulumdan sonra silinir.

**Tarayıcı tarafı.** Satır içi betiğe izin vermeyen Content-Security-Policy, `frame-ancestors
'none'`, `X-Frame-Options: DENY`, `nosniff`, `Referrer-Policy: no-referrer`, kısıtlayıcı
Permissions-Policy ve COOP. Yüklenen SVG logo kendi kısıtlayıcı politikasıyla sunulur. Yönetici
WebSocket'i Origin'i denetler ve oturum bitince kapanır.

**Servis sıkılaştırma.** Windows: *LocalService* hesabıyla çalışır, program Program Files'ta,
veri klasörü yalnız SYSTEM, Yöneticiler ve servise açık. Linux: geçici yetkisiz kullanıcı, salt
okunur sistem, ayrı `/tmp` ve cihazlar, yetki yok, `@system-service` sistem çağrısı filtresi,
`MemoryDenyWriteExecute`. Dosyalar yalnız sahibine açık oluşturulur.

**Güvenlik açığı bildirimi** için herkese açık bir issue yerine info@badnite.tech adresine yazın.

## Durum panosu ve denetim kaydı

Her ekran 20 saniyede bir sürümünü, açık kalma süresini, bellek kullanımını, pilini, şarj
durumunu, çözünürlüğünü ve son betik hatasını gönderir. Sunucu her ekrana 30 saniyede bir ping
atıp gidiş-dönüş süresini ölçer. 60 saniye sessiz kalan bağlantı kapatılır.

**Durum** sayfası şu ekranları işaretler: çevrimdışı, 300 ms'den yavaş, pili %20'nin altında ve
şarjda değil, 24 saatte 10'dan fazla kopmuş, hata bildiren, sunucudan eski sürümde.

**Kayıtlar** sayfası zaman, kişi ve adresle şunları listeler:

| Grup | Olaylar |
|---|---|
| Güvenlik | engellenen adres, hız sınırı aşımı, geçersiz cihaz anahtarı |
| Oturum | kurulum, giriş, hatalı şifre, çıkış |
| Ekranlar | kayıt, eşleştirme, hatalı eşleştirme kodu, ad ya da oda değişikliği, eşleştirme kaldırma, bağlanma, ayrılma (neden ve süreyle), betik hatası |
| Komutlar | her komut ve duyuru, kaç ekrana ulaştığıyla |
| Takvim | toplantı ekleme, düzenleme, silme, kapıdan rezervasyon, erken bitirme |
| Ayarlar | ayarlar, logo, kapı ekranı görünümü, yüklenen görseller, sunucu başlama ve durma |

Kayıtlar 90 gün saklanır. Sunucu günlüğü konsola, Linux'ta journal'a, Windows servisinde veri
klasöründeki `roomcrow.log` dosyasına yazılır.

## Eski ve düşük donanım

Kapı ekranı başka işe yaramayan tabletler düşünülerek yazıldı:

- Hedef Android 7 WebView (Chrome 80) ve Safari 13.
- Kapı kodu panelden ayrı yüklenir: iki dil dahil, sıkıştırılmış hâliyle yaklaşık 30 KB JavaScript. Arayüz,
  React ile uyumlu 4 KB'lık Preact üzerinde çalışır.
- Konteyner sorgularını bilmeyen tarayıcılarda yerleşim görüntü alanı birimlerine döner.
- Bulanıklık efekti ve sürekli animasyon yok; saat dakikada bir yeniden çizilir.

## Nasıl çalışır

```
 tabletler / TV'ler                  tek sunucu (Windows ya da Linux)
┌──────────────┐   HTTPS + WSS    ┌───────────────────────────────────┐
│  /display    │◄────────────────►│  roomcrow                          │
│  kapı ekranı │  sabit sertifika │   ├─ panel ve kapı arayüzü (gömülü)│
└──────────────┘                  │   ├─ REST API                      │
┌──────────────┐                  │   ├─ WebSocket: canlı durum,       │
│  /  panel    │◄────────────────►│   │   komutlar, sağlık             │
│  (tarayıcı)  │                  │   ├─ SQLite: odalar, toplantılar,  │
└──────────────┘                  │   │   ekranlar, denetim kaydı      │
       mDNS _roomcrow._tcp ◄──────│   └─ mDNS duyurusu                 │
                                  └──────────────┬────────────────────┘
                                                 │ isteğe bağlı, 15 dakikada bir
                                                 ▼
                                      Open-Meteo hava durumu API'si
```

Paneldeki bir değişiklik WebSocket ile ilgili ekranlara hemen gider; ekranlar yedek olarak
dakikada bir de kontrol eder.

## Kullanılan teknolojiler

| Bölüm | Teknoloji |
|---|---|
| Sunucu | Rust, Tokio, axum, axum-server, rustls, rcgen |
| Depolama | SQLx ile SQLite (gömülü, WAL), gömülü şema geçişleri |
| Ağda bulma | mdns-sd |
| Güvenlik | Argon2, SHA-256, tower-http (zaman aşımı, gövde sınırı) |
| Servis | windows-service (Windows), systemd birimi (Linux) |
| Arayüz | TypeScript, Preact üzerinde React API'si, Vite, Lucide ikonları, qrcode |
| Tasarım | Apple Human Interface Guidelines'a göre elle yazılmış CSS; sistem yazı tipleri |
| Hava durumu | Open-Meteo (ücretsiz, anahtarsız, yalnız sunucu çağırır) |

## Kaynaktan derleme

Rust (stable) ve Node.js 20 ya da üstü gerekir.

```sh
cd web-ui && npm ci && npm run build && cd ..
cargo build --release            # target/release/roomcrow(.exe)
cargo test
```

Geliştirirken `cargo run -- --data-dir ./data` ve `web-ui` içinde `npm run dev` çalıştırın;
Vite API isteklerini yerel sunucuya iletir.

| Klasör | İçerik |
|---|---|
| `server/src` | `main.rs` açılış ve sunum, `api.rs` REST, `ws.rs` WebSocket ve sağlık, `security.rs` izin listesi, hız sınırı ve başlıklar, `tls.rs`, `audit.rs`, `branding.rs`, `look.rs`, `discovery.rs`, `service.rs` |
| `server/migrations` | SQLite şeması |
| `web-ui/src/display` | Kapı ekranı |
| `web-ui/src/admin` | Panel: durum, ekranlar, odalar, kayıtlar, ayarlar |
| `docs/screenshots` | Buradaki görseller |

## Gizlilik

Roomcrow sizinle ilgili hiçbir veriyi bir yere göndermez. Dışarıya giden tek istek, siz bir şehir
girdiğinizde sunucunun Open-Meteo'ya yaptığı hava durumu sorgusudur.

## Yol haritası

Android kiosk uygulaması, Linux kiosk kurulum betiği, medya oynatma listeleri, Exchange, CalDAV
ve ICS takvimleri, otomatik serbest bırakmalı check-in, imzalı otomatik güncelleme, yeni diller. Ayrıntılar [ROADMAP.md](ROADMAP.md) dosyasında.

## Lisans

[MIT](LICENSE) © Badnite Tech

<p align="center"><a href="https://badnite.tech"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/badnite-tech-white.svg"><img src="assets/badnite-tech-black.svg" width="180" alt="Badnite Tech"></picture></a></p>
