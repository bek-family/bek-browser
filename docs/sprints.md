# bek-browser — sprintlar

Reja: `docs/plan.md`. Har sprint tugagach "Ochiq qolganlar" bo'sh bo'lishi
kerak: yarim qolgan ish keyingi sprintga o'tmaydi.

**Joriy sprint: B7 (Windows, keyin — egasi qachon desa).** B8 (Android) yopildi.

## B0 — Poydevor

**Maqsad:** GTK 4 oynasi: tepada bek-render chizgan panel, pastda WebKitGTK
sahifasi; Wayland'da ham, X11'da ham; yorug' va qorong'i; ekransiz sinov.

| ID | Ish |
|---|---|
| B0-1 | Repo, workspace, lintlar, `cargo xtask check` (fmt, clippy pedantic, testlar) |
| B0-2 | GTK 4 oynasi: tepada panel (bek-dom sahifa, bek-page chizadi), pastda `WebKitWebView` |
| B0-3 | `cargo xtask shot`: brauzer Xvfb'da, oyna PNG'ga |
| B0-4 | Mavzu: panel ham, sahifa ham (`prefers-color-scheme`) tizimning yorug'/qorong'i tanloviga ergashadi; `--theme` |

**Holati (2026-12-07): yopildi.** Panel `crates/browser/ui/`'dagi belgilash
va CSS'dan bek-dom'da quriladi, bek-page chizadi, GTK uni `DrawingArea`'da
ko'rsatadi; ostida `WebKitWebView`. Sarlavha va manzil sahifadan keladi.
Xvfb'da (X11) va haqiqiy Wayland ish stolida (2560×1440, qorong'i) sinaldi:
ikkala holatda panel ham, sahifa ham tizim mavzusiga ergashadi. Topilma:
WebKitGTK 2.52 `prefers-color-scheme`'ni GTK 4.20 eskirgan deb belgilagan
`gtk-application-prefer-dark-theme`'dan oladi — `theme::tell_pages` uni
yangi sozlamaga qarab qo'yadi. HiDPI B3-5'ga ko'chdi: native ilovalarning
zoom'i bilan bitta mexanizm.

## B1 — Yuqori panel

**Maqsad:** brauzerning boshqaruvi — Bek UI'da, sichqoncha va klaviatura
bilan.

| ID | Ish |
|---|---|
| B1-1 | Tablar qatori: ochish, almashish, yopish, sudrab tartiblash |
| B1-2 | Manzil satri: yozish (IME, kirill, `oʻ`), tanlash, nusxa/qo'yish, Enter; xavfsizlik belgisi |
| B1-3 | ← → ⟳; oynani sudrash, yig'ish, kattalashtirish, yopish (menyu B2-8'ga ko'chdi) |
| B1-4 | Hover va kursor (bek-page'ga sichqoncha harakati) |
| B1-5 | Tugmalar: Ctrl+T/W/L/Tab/Shift+Tab, Alt+←/→, F5, Ctrl+R, Ctrl+1…9 |

**Holati (2026-12-07): yopildi.** Panel oynaning sarlavhasi: `WindowHandle`
ichida, bo'sh joyini bosish oynani sudraydi, ikki marta bosish
kattalashtiradi; tugmalar tizim aytgan tomonda (`gtk-decoration-layout`).
Yadro (`browser::Window`) voqea oladi, effekt qaytaradi; GTK qismi
(`linux::Shell`) faqat bajaradi. Har tab o'z `WebKitWebView`'ida, yashirin
tab tirik qoladi — B2-1'ning yarmi shu yerda bitdi. Manzil satri o'z
tahrirlagichi (`field.rs`): kursor, belgilash, so'z bo'yicha yurish,
nusxa/qo'yish, IME preedit va nomzodlar oynasining joyi. Klaviatura
yorliqlari boshqa tartibda ham ishlaydi (kirillda Ctrl+T — birinchi
tartibdagi harf). Sinov: 49 unit test; `cargo xtask try` — brauzer Xvfb'da
xdotool bilan boshqariladi va har qadamdan keyin rasmga olinadi: yozib
Enter, ← →, tabni sudrab almashtirish, Ctrl+L/C/T/V, o'rta tugma bilan
yopish, tab va oyna yopish, hover. Topilmalar: xdotool Xvfb'da ASCII'dan
boshqa harflarni buzadi (WebKit'ning o'z maydonida ham) — kirill va `oʻ`
yadro testlarida; GNOME Wayland'da widget snapshot'i bo'sh chiqadi, shot'lar
X'da olinadi. Menyu B2-8'ga ko'chdi: unga kerakli narsalar (zoom, qidirish,
chop etish, yuklab olishlar) B2'da paydo bo'ladi.

**Ochiq qolganlar:** oynani sudrash, kattalashtirish va yig'ish oyna
menejerini talab qiladi (Xvfb'da yo'q) — haqiqiy Wayland ish stolida qo'lda
tekshiriladi; IME'ni ham.

## B2 — Web tablar

**Maqsad:** saytlar oddiy brauzerdagidek ishlaydi.

| ID | Ish |
|---|---|
| B2-1 | Har tabga WebView; yashirin tab tirik |
| B2-2 | Sarlavha, favicon, yuklanish, URL, orqaga/oldinga holati panelda |
| B2-3 | Yangi oyna so'rovi yangi tab bo'ladi; `target=_blank`, o'rta tugma |
| B2-4 | Sahifada qidirish (Ctrl+F), zoom (Ctrl +/−/0), chop etish |
| B2-5 | Yuklab olishlar: qayerga, jarayon, ochish |
| B2-6 | Ruxsat so'rovlari: kamera, mikrofon, joylashuv, bildirishnoma — panelda |
| B2-7 | Xato sahifalari, sertifikat xatosi; F12 — WebKit inspector |
| B2-8 | Menyu (popover, Bek UI): yangi tab va oyna (Ctrl+N), zoom, qidirish, chop etish, yuklab olishlar |

**Holati (2026-12-07): yopildi.** Panel endi o'zgaruvchan balandlikda:
asboblar qatori ostida kerak bo'lganda qidirish qatori va sayt savoli qatori
chiqadi. Panel va popup'lar umumiy `View` (bek-dom sahifa: chizish, bosish,
hover) va `FieldView` (tahrirlanadigan qator) ustiga qurildi; menyu va
yuklab olishlar ro'yxati GTK popover ichida, Bek dvigateli chizadi.
Saytlar: favicon, yuklanish chizig'i, `target=_blank`/`window.open` —
ochgan sahifadan keyin yangi tab (WebKit yasagan sahifa tabga
"asrab olinadi"), o'rta tugma va Ctrl+bosish — orqadagi tab,
`window.close()`. Qidirish yozilgan sari, Enter/Shift+Enter, F3, Escape;
zoom Chrome qadamlarida, maydonda foizi; chop etish; F12/Ctrl+Shift+I —
WebKit inspector. Yuklab olishlar: Downloads papkasiga band bo'lmagan nom
bilan (`(2)`, `(3)`), nom papkadan tashqariga chiqolmaydi; boshlanganda
ro'yxat ochiladi; faylni ochish va papkasini ko'rsatish. Ruxsatlar (kamera,
mikrofon, ekran, joylashuv, bildirishnoma) va ishonchsiz sertifikat —
qatorda savol, yopilgan tabning savollari rad etiladi; sertifikat "baribir
ochilsa" qulf o'rniga ogohlantirish belgisi. Xato sahifasi Bek ko'rinishida.
Sinov: 71 unit test; `cargo xtask try` (`--serve` — sahifalar mahalliy HTTP
serverda) bilan har biri haqiqiy oynada: qidirish, zoom, menyu, uchala
yangi tab yo'li, joylashuv savoliga javob, yuklab olish va ro'yxat,
inspector, xato sahifasi, self-signed.badssl.com'da sertifikat oqimi, chop
etish oynasi, yangi oyna. Topilmalar: matn qayta yozilsa bek-dom yangi tugun
yaratadi va bosish bilan qo'yib yuborish orasida element yo'qolardi
(`View::write` endi o'zgarmagan matnni qayta yozmaydi); `file://`'da
`download` atributi ishlamaydi (WebKit sahifani ochadi) — yuklab olish
HTTP'da sinaldi; 1-port kabi taqiqlangan portlarni WebKit xatosiz bekor
qiladi; Xvfb'da xdotool F12'ni Alt bilan yuboradi.

## B3 — Native tablar

**Maqsad:** `.wasm` ilova tabda, sayt kabi ochiladi.

| ID | Ish |
|---|---|
| B3-1 | Ilova tabda: apphost, bek-page; fayldan va URL'dan |
| B3-2 | Sichqoncha, g'ildirak, klaviatura, matn, hover |
| B3-3 | Yashirin native tab kadr olmaydi; dvigatel keshi (Python ilova bir marta kompilyatsiya qilinadi) |
| B3-4 | Keng oyna: ilova o'z kengligida, o'rtada; desktopga mos sozlamalar (mavzu, til, matn o'lchami) |
| B3-5 | HiDPI va zoom: panel va native sahifa qurilma piksellarida chiziladi (bek-page'ga masshtab); Ctrl +/−/0 |

**Holati (2026-12-08): yopildi.** `.wasm` manzili (fayl yoki URL) tabda
ilova bo'lib ochiladi: komponent alohida oqimda olinadi va kompilyatsiya
qilinadi (wasmtime keshi `~/.cache/bek-browser`), tugagach oyna
`MainContext::invoke` bilan uyg'otiladi, ilova bek-sdk'ning `apphost`'i
bilan telefondagidek ishga tushadi; sarlavhasi manifestdan. Tab manzili
o'zgarsa turi ham o'zgaradi (web ↔ ilova). Ilova telefon sahifasi
kengligidagi (536) ustunda, o'rtada; ochilguncha "Opening the app", xato
bo'lsa sababi. Sichqoncha — teginish, ushlab sudrash — barmoq, g'ildirak,
hover, matn va IME, Backspace/Enter. Faqat oldingi tab kadr oladi.
Desktopdan: mavzu, til (`LANG`), vaqt zonasi, matn o'lchami
(`gtk-xft-dpi`); ma'lumotlar `~/.local/share/bek-browser/apps/<nom>`.
HiDPI: panel, popup'lar va ilovalar qurilma piksellarida (fraksion ham)
chiziladi; ilova tabida zoom — ilovaning o'z masshtabi. SDK'da: bek-page
`Viewport.scale` (d9bea9a); bek-dom ildizni viewport ichida aylantiradi,
`fixed` joyida qoladi (bek-host f75aa9a, bek-sdk 8162624) — bu topilma
telefonga ham tegishli: uzun sahifa umuman aylanmas edi. Sinov: 75 unit
test (counter `tests/apps`'da: ochiladi, tap soni oshiradi); haqiqiy oynada
counter, calculator (7+8=15), notes, todo (C# — yozish+Enter, 14 vazifa,
g'ildirak va sudrash), Python todo (sovuq kompilyatsiya paytida tab
"Opening", keyin ~2,5 s'da keshdan), gallery, HTTP orqali ilova,
`GDK_SCALE=2` + 125% zoom'da bosish.

## B4 — Store va boshlang'ich sahifa

| ID | Ish |
|---|---|
| B4-1 | Registry: format, joyi, yuklash |
| B4-2 | O'rnatish, yangilash, o'chirish; SHA-256 va imzo |
| B4-3 | Ilova ruxsatlari sahifasi |
| B4-4 | Boshlang'ich sahifa: store, o'rnatilganlar (so'nggi saytlar B5-1'ga — tarix bilan) |
| B4-5 | `<link rel="bek-app">` ko'prigi: manzil satrida "Ilova sifatida ochish" |

**Holati (2026-12-08): yopildi.** Store telefonnikidek: repozitoriya fayli
(`url:`, `key:`) — `BEK_BROWSER_REPOSITORY` yoki
`~/.config/bek-browser/repository`; `index.json` va uning imzosi
(`index.sig`, Ed25519) fon oqimida olinadi, imzo turmasa — rad. O'rnatish:
paket olinadi, `Entry::check` (hajm, SHA-256, nashriyot imzosi, manifest)
dan o'tsa `packages/<nom>.wasm`'ga yoziladi va kompilyatsiya qilinadi;
`installed.json` — versiya, nashriyot, so'zlari, `needs` va ruxsat
berilganlari. Yangilash — indeksdagi versiya yangiroq bo'lsa. Yangi tab
`bek://start`: o'rnatilganlar (harfli plitka, rangi nomdan), store qatorlari
(Install / Installing… / Open / Update / Try again), ilova sahifasi —
nimalar qila olishi (switch, olib qo'yilsa ilova shusiz ishga tushadi:
`network` o'chsa manzillari ham), Open, Remove (ikki bosish, ma'lumotlari
bilan). `bek://<nom>` o'rnatilgan ilovani ochadi. Sayt
`<link rel="bek-app" href>` bilan o'z ilovasini aytsa, manzil satrida
"Open as app" chiqadi (WebKit user script → `bekApp` xabari). Sinov: 83 unit
test (mahalliy HTTP repozitoriyadan o'rnatish va o'chirish, boshqa kalit
imzosi rad etiladi); `cargo xtask try --serve` endi sinov repozitoriyasini
ham beradi (test kalitlari bilan imzolangan, `target/serve`) va brauzer
ma'lumotlarini `target/try`'da saqlaydi: store ro'yxati, Install, plitkadan
ochish, ilova sahifasi, ruxsatni o'chirish, ikki bosishda o'chirish,
qorong'i mavzu, "Open as app". `cargo deny`: rustls olib kelgan ISC va
CDLA qaytdi; RUSTSEC-2026-0620 (curve25519-dalek'ning AVX-512 backend'i,
faqat nightly'da quriladi) sababi bilan e'tiborsiz.

**Ochiq qolganlar:** ochiq repozitoriya yo'q — qaysi ilovalar va qayerda
(masalan, bek-family'ning GitHub Pages'i) e'lon qilinishi egasining
qarori; brauzer sozlanmagan bo'lsa store "No store yet" deydi.

## B5 — Brauzer asoslari

| ID | Ish |
|---|---|
| B5-1 | Tarix va manzil satrida takliflar; boshlang'ich sahifada so'nggi saytlar |
| B5-2 | Xatcho'plar |
| B5-3 | Sessiyani tiklash |
| B5-4 | Sozlamalar: qidiruv tizimi, mavzu, til, ma'lumotlarni tozalash |
| B5-5 | Maxfiy oyna |
| B5-6 | Reklama va kuzatuvchilarni to'sish (WebKit content filter) |

**Holati (2026-12-08): yopildi.** Barcha oynalar bitta profilni bo'lishadi
(`Profile`: tarix, xatcho'plar, store, sozlamalar): bir oynada o'zgargan
narsa (`Effect::Shared`) boshqalarini uyg'otadi va ular sahifalarini qayta
ko'rsatadi — avval har oyna o'z nusxasini yozib, bir-birinikini o'chirardi.
Tarix (`history.json`, faqat http/https, ochilmagan sahifa yozilmaydi)
manzil satrida takliflar (Enter qatori, xatcho'plar, tarix; ↑↓ bilan
tanlanadi) va boshlang'ich sahifada "Recent sites"; xatcho'plar
(`bookmarks.json`) — manzil satridagi yulduzcha yoki Ctrl+D. Sessiya
(`session.json`): har oddiy oynaning varaqlari o'zgarishi bilan yoziladi;
boshqalari ochiq turganda yopilgan oyna unutiladi, oxirgisi qoladi;
birinchi oyna manzilsiz ochilsa hammasi tiklanadi. Sozlamalar
(`bek://settings`, menyuda; `~/.config/bek-browser/settings.json`):
qidiruv tizimi (DuckDuckGo, Google, Bing, Yandex), ko'rinish (tizimdagidek,
yorug', qorong'i — `--theme` ustun), til (tizimdagidek, English, Oʻzbekcha,
Русский: brauzerning o'z sahifalari `ui/words/{uz,ru}.tsv` bo'yicha
tarjima qilinadi, saytlarga ham shu til so'raladi), ishga tushganda nima
ochilishi, kuzatuvchilarni to'sish, tarixni va saytlar ma'lumotlarini
(cookie, storage, kesh) tozalash. Cookie'lar endi diskda saqlanadi
(`cookies.sqlite`) — WebKit ularni sukut bo'yicha faqat xotirada tutardi.
Maxfiy oyna (Ctrl+Shift+N, menyu, `--private`): o'z vaqtinchalik
`NetworkSession`'i, tarixi xotirada, sessiyaga kirmaydi, binafsha chiziq va
boshlang'ich sahifada izoh. To'sish: `blocking.rs`'dagi xostlar WebKit
content filter'iga kompilyatsiya qilinadi va har sahifaga qo'yiladi,
sozlamada o'chirilsa olinadi. Sinov: 97 unit test (har sahifaning har so'zi
ikki tilda bor; ikki oyna bir profilda; maxfiy oyna; sessiya); `cargo xtask
try` endi `--private` va `--keep` (oldingi ishga tushirish ma'lumotlari
bilan) oladi va `tests/pages/{storage,trackers}.html` bilan haqiqiy oynada
sinaldi: sozlamalar, qorong'i, uz/ru, Yandex qidiruvi, tarix va saytlar
ma'lumotlarini tozalash, cookie qayta ishga tushgandan keyin, maxfiy oyna
diskka hech narsa yozmasligi, ikki oynali sessiya tiklanishi, to'sish
yoqilganda va o'chirilganda.

**Ochiq qolganlar:** yo'q.

## B6 — Tarqatish

| ID | Ish |
|---|---|
| B6-1 | `.deb` va Flatpak |
| B6-2 | Standart brauzer bo'lish; ikon; `.desktop` |
| B6-3 | Yangilanishni tekshirish |
| B6-4 | README, qo'llanma |

**Holati (2026-12-08): yopildi.** `packaging/`: `.desktop` (http, https,
html, `bek://`, `.wasm`; "New Window", "New Private Window" amallari;
uz/ru tarjimalari), SVG ikon, AppStream metainfo — `desktop-file-validate`
va `appstreamcli validate` toza. `cargo xtask deb`: release build,
`usr/bin`, `.desktop`, ikon, metainfo, `copyright`; `Depends` binar
o'zi bog'langan kutubxonalardan (`objdump` NEEDED → `dpkg -S`), GTK 4.20 /
WebKitGTK 2.50 / GLib 2.80 eng kichik versiyalari va libc6 ishlatilgan
eng yangi GLIBC belgisidan; fayllar 755/644. Toza `ubuntu:26.04`
konteynerida `apt install ./…deb` o'rnatdi, yetishmagan kutubxona yo'q;
paketdagi binar Xvfb'da sahifani ochdi. `cargo xtask flatpak`: crate'lar
`cargo vendor` bilan `target/flatpak/vendor`ga, `packaging/flatpak`
manifesti GNOME 50 runtime'da oflayn yig'iladi (Flathub'ning Rust'i
1.98.1 — `--ignore-rust-version` bilan yig'iladi), `bek-browser.flatpak`
bundle; o'rnatib Xvfb'da sinaldi. Buning uchun bek-sdk'ning `render`
(shriftlar) va `apphost` (wit) crate'lari o'z fayllarini ichiga oldi
(bek-sdk 3d69b54): ular endi repozitoriyasiz ham to'liq. Bitta nusxa:
`GApplication` `HANDLES_COMMAND_LINE` — ikkinchi ishga tushirish
manzillarini ishlab turgan brauzerga beradi (`Event::Open`: oxirgi
ishlatilgan oynada yangi varaqlar), manzilsiz yoki `--private` — yangi
oyna; nisbiy fayl yo'li chaqiruvchi papkasidan; faqat `--shot` alohida
ishlaydi. Standart brauzer: Sozlamalar → About'da holati va "Make it the
default" (gio: http, https, text/html, xhtml uchun); Flatpak ichida —
"tizim sozlamalarida tanlanadi". Yangilanish: GitHub'ning oxirgi
release'i (`BEK_BROWSER_UPDATES` o'rniga), kuniga bir marta fon oqimida
va "Check for updates" bilan; yangisi chiqsa About va menyuda "Update to
…", "Download" uning sahifasini ochadi; release hali yo'q (404) — "eng
so'nggi"; Flatpak'da tekshirilmaydi. `docs/guide.md` — foydalanuvchi
qo'llanmasi (o'rnatish, oyna, tugmalar, ilovalar va store, sozlamalar,
maxfiy oyna, nima qayerda saqlanadi); README'da o'rnatish va yig'ish.
`cargo xtask try`: o'z D-Bus'i, `.desktop` sinov ma'lumotlariga
o'rnatiladi, `run ARG…` qadami (ikkinchi ishga tushirish), `--serve`
sinov release'ini ham beradi. Sinov: 105 + 5 unit test; real oynada
ikkinchi ishga tushirish, menyudagi va About'dagi yangilanish, "Make it
the default" (`mimeapps.list`), "Download".

**Ochiq qolganlar:** yo'q. Egasining qarori: GitHub'da release
(`.deb` va `.flatpak` bilan) chiqarish va Flathub'ga yuborish —
yangilanish tekshiruvi release chiqqach ishlaydi.

## B6.1 — Ilovalar ish stolida; masofaviy `.wasm`

Egasining so'rovi (2026-12-09): brauzerdan o'rnatilgan ilova PWA kabi
ish stoliga o'z ikoni bilan chiqsin va desktop ilovadek ishlasin; masofaviy
`.wasm` fayllar ham ochilsin.

| ID | Ish |
|---|---|
| B6.1-1 | Sahifadagi `.wasm` havolasi va `application/wasm` javobi ilova bo'lib ochiladi |
| B6.1-2 | "Add to desktop": `.desktop` yozuvi, ikon, ilovaning o'z oynasi (`--app`) |

**Holati (2026-12-09): yopildi.** Manzil qatoriga yozilgan masofaviy
`.wasm` avval ham ochilardi; endi sahifadagi havola ham: WebKit'ning
`decide-policy`'sida odam bosgan havola (yoki forma) `.wasm`'ga borsa,
yoki server `application/wasm` bilan javob bersa, WebKit uni yuklab olmaydi
— yadro `News::App` bilan ilovani sahifadan keyingi yangi varaqda ochadi
(sahifa hech narsa ko'rsatmagan bo'lsa — o'sha varaqning o'zida).
Yuklovchi endi baytlarni tekshiradi (`\0asm`); `.wasm` manzil veb-sahifa
bilan javob bersa (GitHub'ning fayl sahifasi), varaq o'sha sahifani
ko'rsatadi va undagi "Raw" havolasi ilovani ochadi. "Add to desktop":
ilova varag'ida menyu bandi (maxfiy oynada yo'q) va o'rnatilgan ilova
sahifasida tugma; `crate::desktop` `~/.local/share/applications`ga
`io.github.bek_family.Browser.app_<nom>.desktop` (manzil uchun — FNV-1a
xeshi) va `bek-browser/icons/`ga SVG ikon (harfi, start sahifadagi rangi)
yozadi; menyudan qo'shilganda ilova o'z oynasida ochiladi, varag'i
yopiladi; "Remove from desktop" va ilovani o'chirish yozuvni oladi.
`bek-browser --app <nom yoki manzil>`: alohida `GApplication`, ID va
prgname yozuv nomi bilan bir xil — ish stoli uni o'sha ilova deb
ko'rsatadi, ikkinchi ishga tushirish oynani oldinga chiqaradi; GTK
`HeaderBar` (ilova nomi, Orqaga), yadroning `AppWindow`'i chizadi;
Alt+Left, Ctrl+R, Ctrl+±/0, Ctrl+W; ilova ochmoqchi bo'lgan manzillar
brauzerga beriladi. Flatpak'ga `xdg-data/applications:create` ruxsati,
yozuv `flatpak run … --app` bilan. `cargo xtask try`'ga `start ARG…`,
`screen NAME` (butun ekran, ffmpeg), `at X Y` qadamlari. Sinov: 113 + 6
unit test; real oynada (Xvfb): `.wasm` havola, kengaytmasiz
`application/wasm` havola, GitHub-simon sahifa va uning "Raw" havolasi,
yangi varaqqa yozilgan kengaytmasiz manzil; do'kon sahifasidagi tugma
(yozuv va ikon fayllari), `--app counter` oynasi (bosish, zoom, ikkinchi
ishga tushirish, Ctrl+W, qorong'u mavzu, o'rnatilmagan ilova), menyudan
masofaviy ilovani qo'shish (varaq yopilib, oyna ochildi).

**Ochiq qolganlar:** yo'q.

## B6.2 — Ilovaga istalgan fayl (`pick`)

Egasining so'rovi (2026-12-09): ilovalar fayl tizimiga chiqa olsin — ikki
yo'ldan "b" tanlandi: ilova istalgan faylni ochish oynasi orqali olsin.

| ID | Ish |
|---|---|
| B6.2-1 | bek-sdk: `pick` interfeysi, apphost'da, `examples/notepad` |
| B6.2-2 | Brauzer: GTK `FileDialog` (varaqda va `--app` oynasida) |

**Holati (2026-12-09): yopildi.** bek-sdk de2e21e: telefon dunyosiga
`pick` — `open(types)`, `save(name, data)` (har biri pikerning raqami;
0 — ochilmadi), `answer(id)` (opened, saved, cancelled, failed). Fayl
faqat odam tanlaganda keladi, shuning uchun manifest hech narsa
so'ramaydi; bir vaqtda bitta piker, 64 MiB gacha. Embedder
`App::take_pick_asks` bilan so'rovni oladi, `App::answer_pick` bilan
javob beradi; pikeri yo'q embedder (`Setup::picker: false` — bek-preview,
telefon) uchun `open` darhol 0. `pick`'ni chaqirmaydigan ilovalar yangi
import olmaydi (eski hostlarda ochiladi). `examples/notepad` (headless
testi bilan) — matnni ochadi, tahrirlaydi, saqlaydi; `tests/apps`'da
ham. Brauzer: `Effect::Pick` → `picker.rs` GTK `FileDialog` (turlar
filtri, saqlashda taklif qilingan nom), fayl `gio` bilan o'qiladi/yoziladi
(avval hajmi tekshiriladi), javob `Event::Picked` bilan; `--app`
oynasida ham. GNOME'da (va Flatpak'da) GTK dialogni portal orqali
ochadi — Flatpak'ka qo'shimcha ruxsat kerak emas. Sinov: 114 + 6 unit
test (ilovaga tanlangan fayl yetib borishi); real oynada (Xvfb,
`GDK_DEBUG=no-portals` — Xvfb'da GNOME portali dialog bera olmaydi):
fayl ochildi, tahrirlandi, boshqa nom bilan saqlandi (fayl mazmuni
tekshirildi), Escape — "Nothing was picked", `--app` oynasida ochish.

**Ochiq qolganlar:** yo'q. Portal dialogi (GNOME, Flatpak) bu mashinada
Xvfb'da ko'rsatib bo'lmaydi — egasining ish stolida ko'rinadi.

## B6.3 — Ilovalarda picker; varaqning orqaga yo'li

Egasining xabari (2026-12-09, Music va Files skrinshotlari bilan): "qani
picker? orqaga qaytish ham yo'q".

**Holati (2026-12-09): yopildi.** bek-sdk 35756b0: `pick`ga `offered()`
(qurilmada piker bormi — ilova tugmani faqat shunda ko'rsatadi),
`copy-in(types, path)` va `copied(id)`: odam tanlagan istalgan sondagi
fayl ilovaning shared papkasiga qurilma tomonidan nusxalanadi (ilova
xotirasidan o'tmaydi, nom band bo'lsa "nom (2).ext"; `files` kerak);
`apphost::copy_into`. Brauzer: `open_multiple` va nusxalash `gio`
fon oqimida. Ilovalar (0.2.0): Music — "Add songs" (bo'sh sahifada va
Shuffle all yonida, "Adding…"); Files — papkada "Add files", faylda
"Save a copy", natija yozuvi bilan (music be1d8f0, files 130954b).
Orqaga: varaq endi o'zi ko'rsatgan, sahifasi o'zi qaytara olmaydigan
manzillarni (start sahifasi, ilova, ilovaga almashgan sayt) eslaydi
(`Tab::earlier`/`later`, `window/travel.rs`): ← avval ilovaning o'z
Back'i (papka, pleyer, dialog), keyin sahifa tarixi, keyin shu ro'yxat;
→ teskarisi; ← ilova Back'ni olganda ham yoqilgan ko'rinadi; turi
almashganda eski sahifaning sarlavhasi, ikoni, yuklanishi unutiladi.
Sinov: 116 + 6 unit test; real oynada (Xvfb, `GDK_DEBUG=no-portals`):
Music'da ikki mp3 bir yo'la qo'shildi (teglari bilan ro'yxatda), Files'da
Documents'ga fayl qo'shildi ("One file added"), "Save a copy" bilan
nusxa saqlandi (baytlari bir xil), ← fayl → papka → Browse; start
sahifasi → ilova → ← start ("New tab") → → ilova.

**Ochiq qolganlar:** yo'q.

## B6.4 — Ilovalarda tovush va video; Photos'da picker

Egasining xabari (2026-12-09, Music pleyeri skrinshoti bilan): "play
ishlamadi, photos va boshqa ilovalarda ham fileni tuzat"; "video ham nega
ishlamaydi?". Sabab: brauzer ilovalarning `audio` va `video` so'rovlarini
umuman bajarmasdi (faqat telefon bajaradi) — ilova "o'ynayapti" deb
turardi, hech narsa chalinmasdi.

**Holati (2026-12-09): yopildi.** `crates/linux/src/media.rs`:
GStreamer (gstreamer-rs 0.25; GTK'ning media moduli bu tizimda yo'q):
tovush — bitta `playbin` hamma ilovalarga (telefondagidek bitta qo'shiq),
nima chalinayotgani (`AudioView`: yo'li, pauza, o'rni, uzunligi) har
250 ms va har o'zgarishda hamma oynalarga (`Event::Audio`); tugagach
`playing` yo'q bo'ladi — Music keyingisiga o'tadi. Video — har ilovaga
o'z `playbin`'i, `videoconvert ! videoscale` (≤ 960 px, RGBA) `appsink`'ka,
oxirgi kadr GTK oqimiga (`Event::VideoFrame` → `put_video_frame`),
tugashi `Event::VideoEnded`. Muhim: oqimlardan GTK'ka `invoke` idle
ustuvorlikda edi — video o'ynaganda ilova doim kadr so'ragani uchun hech
kelmasdi; endi `DEFAULT` (waker ham). Yadro: `Effect::Audio`/`Video`,
`window/media.rs` (qo'shiq qaysi ilovaniki, qaysilar video o'ynaydi);
ilova tabi yopilsa yoki boshqa sahifaga o'tsa uning qo'shig'i va videosi
to'xtaydi; qo'shiq chalayotgan ilova orqadagi tabda ham uyg'onadi
(keyingi qo'shiqqa o'tishi uchun). `--app` oynasida ham. `.deb`:
`Recommends: gstreamer1.0-plugins-base, -good, -libav`; `cargo xtask try`
`BEK_BROWSER_MUTE` bilan (fakesink, o'z tezligida — sinov ovoz
chiqarmaydi). GStreamer dev fayllari `~/.local/bek-tools/gtkdev`'ga.
Photos 0.2.0: "Add photos" (Pictures'ga), "Add videos" (Movies'ga), ko'rishda
"Save a copy" (64 MB gacha; kattasiga "juda katta" deydi). Sinov: 118 + 6
unit test; real oynada (Xvfb, ovozsiz): Music — qo'shiq chalinadi, tasma
va vaqt yuradi, tugagach keyingisi, pleyerda 0:02/0:04, pauza vaqtni
to'xtatadi, davom ettirish yuradi; `--app` oynasida ham; Files — Play →
Stop → tugagach Play; Photos — mp4 (H.264) kadrlari yuradi, oxirida "Play
again"; rasm qo'shildi (kichik rasmi bilan), nusxasi saqlandi (baytlari bir
xil).

**Ochiq qolganlar:** yo'q.

## B6.5 — Vault; ilovadan clipboard'ga; slayderlar

Egasining xabari (2026-12-09): "endi birorta wow effect beradigan ilova
kerak", "desktop uchun kerak hozir"; takliflardan birinchisi — "Vault
dermidi". Oflayn parollar seyfi: tarmoq ruxsati yo'q, faqat `storage`.

| # | Ish |
| --- | --- |
| B6.5-1 | bek-sdk: `clipboard` interfeysi (`copy(text, secret)`), faqat odam bosgan voqeada bajariladi |
| B6.5-2 | bek-sdk `page`: `<input type=range>` sichqon bilan suriladi, bosilgan joyga o'tadi |
| B6.5-3 | Brauzer: `Effect::Copy`/`CopySecret` → GTK clipboard; sir 30 s dan keyin o'chiriladi |
| B6.5-4 | `bek-family/vault` ilovasi, do'konda |

**Holati (2026-12-09): yopildi.** bek-sdk f3b61fe (`clipboard`: yangi
`wit` interfeysi, ilova uni chaqirmasa hech narsa import qilmaydi;
`copy` faqat `document.has_events()` paytida — ilova o'zicha clipboard'ga
yozolmaydi; 64 KiB gacha) va 932937e (`page/slide.rs`: slayder qiymati
oxirgi joylashuvdagi min/max/step bo'yicha; `Drag::Sliding`; bosish
slayderni o'sha joyga suradi). Brauzer: `crates/linux/src/copying.rs` —
matn oynaning clipboard'iga, sir bo'lsa 30 s dan keyin olib tashlanadi,
agar o'shandan beri boshqa narsa nusxalanmagan bo'lsa (`COPIES` sanog'i
va `is_local()`); varaqda ham, `--app` oynasida ham. Vault 0.1.0
(`bek-family/vault`, private): bosh parol (kamida 8 belgi, kuch
ko'rsatkichi), Argon2id (64 MiB, 2 o'tish) + XChaCha20-Poly1305, sarlavha
AAD sifatida; ro'yxat (sarlavha bo'yicha, qidiruv "N of M"), yozuv
(Copy, Show/Hide, kuch, o'chirishdan oldin so'rov), tahrirlash
(generator: 8–64 slayder, raqamlar, belgilar), menyu: bosh parolni
almashtirish, `.bekvault` nusxasini saqlash va boshqa seyfdan qo'shish
(`pick`; takrorlari qo'shilmaydi), qulflash; 5 daqiqa tegilmasa o'zi
qulflanadi, kalit va parollar xotiradan nollanadi. Sinov: Vault'da 6 unit
test, 3 headless test (birinchi ishga tushirish, boshqarish, o'zbekcha
qorong'i), `bek-app lint`; brauzerda (Xvfb) har ekran qo'lda: yaratish,
qulfda Enter, noto'g'ri parol, qo'shish, generator (slayder surish va
bosish), nusxalash — joylangan matn bir xil, 31 s dan keyin clipboard
bo'sh; eksport (fayl `BEKVAULT` bilan), o'chirish (Keep/Delete), import
(noto'g'ri parol, "One password added", qayta importda "Nothing new"),
bosh parolni almashtirish (noto'g'ri joriy, qisqa, mos emas, muvaffaqiyat;
eski parol rad, yangisi ochadi), qidiruv, Back, avto-qulf (5 daqiqada),
o'zbek/rus, qorong'i mavzu. Brauzer: 118 + 6 unit test.

**Ochiq qolganlar:** yo'q.

## B6.6 — Ilovalardagi matn maydonlari desktopdagidek

Egasining xabari (2026-12-09, Vault'ning "New password" sahifasi
skrinshoti bilan): "inputlarimiz nega bunaqa g'isht? na bir focus bor,
na bir cursor (animation) bor? na paste bor? na Ctrl+V ishlamaydi".
Sabab: Bek sahifasidagi maydonning tahrir modeli telefon klaviaturasiniki
edi — yozilgani oxiriga qo'shilardi, Backspace oxirgi harfni olardi;
caret, belgilash va clipboard yo'q edi; fokus faqat chegara rangini
o'zgartirardi (1px).

| # | Ish |
| --- | --- |
| B6.6-1 | bek-sdk `render`: paragrafda caret o'rni, bosilgan joyning matndagi o'rni, belgilash qutilari |
| B6.6-2 | bek-sdk `page`: `Editor` — caret, belgilash, harakatlar, o'chirish, cut/copy, miltillash, aylantirish; chizish |
| B6.6-3 | bek-dom: fokusdagi maydonga 2px accent halqa |
| B6.6-4 | Brauzer: tugmalar, sichqon, o'ng tugma menyusi, clipboard, I-kursor, oyna faolligi |

**Holati (2026-12-09): yopildi.** bek-host 1afbfdc (`input:focus` ga
`box-shadow: 0 0 0 1px` accent — chegara bilan 2px, o'lcham o'zgarmaydi;
`x-search` ichidagisiga yo'q; bek-host testlari 197/197). bek-sdk
f9c97da: `render/caret.rs` (cosmic-text `hit`, `cursor_position`,
`highlight` ustidan, baytlar qatorlar bilan birga); `page/edit`
(`Editor`: `follow` — fokusdagi maydon, ilova qiymatni o'zgartirsa caret
oxiriga; `act` — `Move`/`Insert`/`Erase`/`SelectAll`/`Enter`; `press` —
bosish, 2 marta so'z, 3 marta hammasi, boshqa joyda fokus ketadi;
`drag`, `context`, `cut`, `selected_text` — parolniki hech qachon;
`abilities`; miltillash 530 ms, harakatdan keyin 10 s, keyin doimiy va
hech kimni uyg'otmaydi) va `controls/edited.rs` (fokusdagi maydon:
ellipsissiz, caret ko'rinishi uchun aylantirilgan, belgilash ostida,
caret 2px). Brauzer: `AppInput` — `Press{count, shift}`,
`Key(key, modifiers)`, `Paste`, `Copy`, `Cut`, `SelectAll`, `Menu`,
`Focus`; nusxa `take_copied` orqali clipboard'ga; `linux/apps.rs` —
Ctrl+V/Shift+Insert (clipboard'dan o'qib), Ctrl+C/Ctrl+Insert,
Ctrl+X/Shift+Delete, Ctrl+A, boshqa tartibda ham (`shortcut_key`);
fokusdagi maydon yo'q bo'lsa tugmalar oynaniki; `field_menu.rs` — o'ng
tugmada Cut/Copy/Paste/Select all (mumkin bo'lmagani o'chirilgan,
o'zbek/rus); matn maydoni ustida I-kursor; oyna faol bo'lmasa caret
ko'rinmaydi. Sinov paytida topilgan xato: o'tib ketgan miltillash vaqti
oynani 0 ms taymer bilan qayta-qayta uyg'otib, GTK chizishini to'xtatib
qo'yardi — endi tick keyingi miltillashni darhol hisoblaydi (test bor).
`cargo xtask try`: `right X Y`, `at X Y TUGMA`. Sinov: bek-sdk 16 ta
`edit` testi + 4 ta `caret` testi, brauzer 120 + 6 (yangi: tahrir/
nusxa/joylash, miltillash uyg'otishi); Xvfb'da qo'lda: caret va halqa,
strelkalar, Shift+Home, so'z bo'yicha, Ctrl+A/C/V, menyu orqali Cut →
Paste → Select all, parol maydonidan Ctrl+C/X bloklangani (joylanganda
avvalgi URL chiqdi), uzun qator aylanishi va Home, Notes'da Enter va ↑,
sichqon bilan sudrash, boshqa joy bosilganda fokus ketishi, Ctrl+L
maydon fokusda ham ishlaydi, `--app` oynasi, o'zbekcha menyu, orqadagi
oynada caret yo'q.

**Ochiq qolganlar:** yo'q.

## B6.7 — 0.1.0 release

Egasining so'rovi (2026-12-09): "release qilchi qayta yig'ib" — `.deb`ni
boshqa qurilmada sinash uchun.

**Holati (2026-12-09): yopildi.**
https://github.com/bek-family/bek-browser/releases/tag/v0.1.0 (teg
`ffaf275`da): `bek-browser_0.1.0_amd64.deb`, `bek-browser-0.1.0.flatpak`,
`SHA256SUMS`. Metainfo'da 0.1.0 sanasi va matni yangilandi. Flatpak
to'plamida endi `--runtime-repo` (Flathub) bor — GNOME 50 runtime'i
bo'lmagan kompyuterda `flatpak install` uni o'zi taklif qiladi.
Yig'ishda earlyoom rustc'ni to'xtatdi (20 ta LTO jarayon xotirani
to'ldirdi): endi cargo flatpak-builder'ning `--jobs` sonini oladi,
`cargo xtask flatpak` yadrolarning to'rtdan birini beradi.

Sinov:
- `.deb` toza `ubuntu:26.04` konteynerida `apt install` bilan
  o'rnatildi, yetishmagan kutubxona yo'q. Xvfb'da do'kon GitHub
  Pages'dan yuklandi, Calculator o'rnatilib ochildi.
- Flatpak `--user` o'rnatildi va o'z Xvfb ekranida (Wayland'siz) xuddi
  shu yo'lni o'tdi; so'ng o'chirildi, `~/.var/app` ma'lumoti ham
  tozalandi.
- Release fayllari ommaviy havoladan yuklab olinib, `sha256sum -c`
  o'tdi. `releases/latest` `v0.1.0`ni qaytaradi — yangilanish
  tekshiruvi ishlaydi.

**Ochiq qolganlar:** Flathub'ga yuborish — egasining qarori.

## B6.8 — 0.1.1 release

Egasining so'rovi (2026-12-15): do'konga Ob-havo qo'shildi va u alohida
oynada shahar topa olmadi.

**Holati (2026-12-15): yopildi.**
https://github.com/bek-family/bek-browser/releases/tag/v0.1.1

- **Xato:** `Store::keep` o'rnatilgan ilovaning faqat `needs`ini yozardi,
  manifestidagi `network`ni esa yo'q; `AppTab` esa tarmoqni `network`
  ruxsatiga qarab beradi. Do'kondan o'rnatilgan ilova tarmoqsiz qolardi
  (havola yoki fayldan ochilgani — yo'q). Endi sayt nomlagan ilovaning
  `needs`ida `network` ham bor, ilova varag'ida qaytarib olinadi
  (`needs_of`, testi bilan).
- **Tarkibi:** egasining qarori bilan faqat shu tuzatish — teg `v0.1.1`
  `v0.1.0` ustidagi `e75a680`da, `main`da emas: `main`dagi Android ishlari
  desktopni ham o'zgartiradi (qo'yib yuborilgan sahifa siljib boradi).
- **Sinov:** bir ilova (faqat `network` bilan) sinov do'konidan 0.1.0 va
  0.1.1'da o'rnatildi: birinchisida tarmoqsiz, ikkinchisida ishladi.
  `.deb` toza `ubuntu:26.04` konteynerida, Flatpak o'z Xvfb ekranida:
  do'kondan Ob-havo o'rnatilib, `--app` oynasida ochildi. Fayllar ommaviy
  havoladan yuklab olinib, `sha256sum -c` o'tdi.

**Ochiq qolganlar:** yo'q.

## B7 — Windows (keyin)

WebView2, Win32 oyna, installer. Yadro va panel o'zgarmaydi, faqat old qism
yoziladi.

## B8 — Android, brauzer ko'rinishida

Egasining so'rovi (2026-12-10): "browser bo'lsa browser, faqat ilovalarni
hammasini ishlatib ko'rmoqchiman" — Poco X3 NFC'da (Android 12) do'kondagi
ilovalar ishlashi kerak. bek-host'ning APK'si bunga yaramaydi: u eski
`bek:host` dunyosidagi ilovalarni ochadi, do'kondagilar esa `bek:phone`'da.

**Maqsad:** yadro (`crates/browser`) o'zgarmay telefonda ishlaydi; yangi
old qism `crates/android` uni GameActivity'da ko'rsatadi, xuddi
`crates/linux` GTK'da ko'rsatganidek.

| ID | Ish |
|---|---|
| B8-1 | `crates/android` (cdylib, android-activity/GameActivity), Gradle loyihasi `android/`, `cargo xtask apk [--install]` |
| B8-2 | Ekran: tizim panellari ostida panel, uning ostida tabning sahifasi, ustida popup; zichlik (dpi) bo'yicha masshtab; yorug'/qorong'i |
| B8-3 | Teginish: panelda bosish, sahifada bosish va sudrash (scroll, swipe), popup tashqarisiga bosilsa yopiladi; Back tugmasi: ilova → tab tarixi → fon |
| B8-4 | Klaviatura: telefon klaviaturasi matn maydoni fokusda chiqadi, yozilgani (bashorat, kirill, `oʻ`) va o'chirilgani maydonga boradi, ✓ — Enter; sahifa klaviatura ustida qoladi |
| B8-5 | Platforma: ma'lumot ilovaning ichki papkasida, tizim tili, clipboard, tizimdan uyg'otish |
| B8-6 | Ilovalar: musiqa (MediaPlayer), fayl tanlash va saqlash (Android'ning oynasi); veb-sahifalar o'z tabida (WebView) |
| B8-7 | Telefonda menyu: desktopga tegishli bandlar (yangi oyna, chop etish, ish stoli, dasturchi vositalari) yashiriladi |
| B8-8 | Sinov: Poco'da do'kondagi har ilova o'rnatilib ishlatiladi; hujjatlar |

**Holati (2026-12-10): yopildi.** Poco X3 NFC'da (MIUI 14, Android 12)
sinaldi, `cargo xtask apk --install` bilan.

- **Ekran va qo'l:** panel tizim panellari ostida, sahifa navigatsiya
  paneli (yoki klaviatura) ustigacha, menyu sahifa ustida; zichlik 2,75.
  Bosish, sudrash, ikki marta bosish; boshlang'ich sahifa va sozlamalar
  ham endi sudrab aylantiriladi (yadroda, desktopda ham).
- **Klaviatura:** Gboard'ning bashorati so'zni almashtiradi ("Non" →
  "None "), ↵ ko'p qatorli maydonda yangi qator, bir qatorlida Enter;
  telefon raqamiga raqamli, parolga o'rganmaydigan klaviatura; Back avval
  klaviaturani yopadi.
- **Do'kon:** 14 ilovaning hammasi telefonda o'rnatildi va ochildi:
  Kalkulyator (7+8=15), Taqvim, Soat (sekundomer), Kontaktlar (kontakt
  saqlandi), Fayllar ("Nusxasini saqlash" Downloads'ga bir xil baytda),
  Musiqa (Android oynasidan 2 qo'shiq, MediaPlayer chaladi va pauza),
  Eslatmalar, Rasmlar (2 surat, surib o'tish), Vazifalar — Python'dagisi
  ham, C#'dagisi ham, Seyf (bosh parol, yozuv, slayder, nusxalangan parol
  30 soniyadan keyin clipboard'dan o'chadi). Kamera, Telefon, Xabarlar
  desktopdagidek bo'sh ishlaydi.
- **Veb:** sahifa o'z tabida, WebView'da; sarlavha, manzil, yuklanish,
  orqaga/oldinga panelga keladi; Back sahifa tarixida yuradi.
- **Topilib tuzatilganlar:** shaffof maydonning fokus halqasi uni ichidan
  bo'yardi (bek-render: soya endi faqat quti tashqarisida, bek-sdk
  `206da8f`, desktopda ham); bo'sh turgan brauzer CPU'ning 22%ini olardi
  (har uyg'onishda butun ekran qayta yig'ilardi) — endi ~0,3%; tarixsiz
  tabda Back cheksiz aylanardi; menyu tashqarisiga bosilganda menyu
  ekranda qolardi; fondagi ilova clipboard'ni o'qiy olmagani uchun parol
  o'chmay qolardi.

**Qilinmaganlar (keyingi qadam, egasi aytsa):** video (Rasmlardagi video
darhol tugaydi), telefon kamerasi. Uzoq bosish menyusi, inertsiya, web
sahifa ustidagi menyu va yuklab olish B8.1'da qilindi. APK debug kaliti
bilan imzolangan; MIUI har o'rnatishda "USB orqali o'rnatish"ni so'raydi.

## B8.1 — Telefonda qolgan to'rttasi

Egasining so'rovi (2026-12-10): "1-4 ni qil" — B8'da qilinmaganlardan
dvigatel va brauzerga tegishlilari (video va kamera Bek OS'ga o'tmagani
uchun keyinga qoldi).

| ID | Ish |
|---|---|
| B8.1-1 | Matn maydonini uzoq bosganda menyu: Kesish, Nusxalash, Joylash, Hammasini belgilash — ilova maydonida ham, manzil satrida ham |
| B8.1-2 | Inertsiya: barmoq tez surib qo'yib yuborgan sahifa sekinlashib aylanishda davom etadi (bek-sdk `page::Flick`; ilova sahifalari, boshlang'ich sahifa, sozlamalar) |
| B8.1-3 | Panel menyusi va manzil takliflari web sahifa ustida ko'rinadi (sahifa yashirilmaydi) |
| B8.1-4 | Web sahifadan yuklab olish: fayl Downloads'ga, tizim bildirishnomasi bilan |

**Holati (2026-12-10): yopildi.** Poco'da sinaldi:

- **Menyu:** Eslatmalar sarlavhasida uzoq bosish — o'zbekcha menyu,
  belgilanmagan matnda Kesish/Nusxalash o'chiq; "Hammasini belgilash",
  keyin yana uzoq bosish — belgilash saqlanadi, to'rttasi faol;
  "Nusxalash" → matn qismida "Joylash" matnni qo'ydi. Manzil satrida ham
  menyu chiqadi. Topilma: barmoq tekkan zahoti ketgan oddiy bosish
  belgilashni olib tashlardi — endi bekor qilingan bosish (`AppInput::
  Cancel`) maydonni avvalgi holiga qaytaradi (yadroda test bilan); uzoq
  bosish har sikl aylanishida tekshiriladi, chunki ushlab turilgan barmoq
  to'xtovsiz MOVE yuboradi va kutish hech tugamaydi.
- **Inertsiya:** boshlang'ich sahifada 500 px surish, C# Vazifalar'da 20
  vazifali ro'yxat — sahifa sekinlashib davom etadi, chekkada to'xtaydi.
  bek-sdk `ca062ce`/`2cd6d8e` (`page::Flick`, 4 test). Desktopda sichqon
  bilan sudrash GTK'da qo'yib yuborish bermaydi — u yerda touchpad'ning
  o'z kinetik aylantirishi bor.
- **Web ustidagi popup:** menyu va manzil takliflari WebView ustidagi
  qatlamda (`PopupLayer.java`), qatlam har teginishni brauzerga uzatadi:
  masshtab "+" bosildi (110%), tashqariga bosish menyuni yopdi, sahifa
  doim ko'rinib turdi.
- **Yuklab olish:** v0.1.0 relizidagi `SHA256SUMS` Downloads'ga to'g'ri
  nom bilan (server bergan `filename`; eski WebView `.bin` qo'shardi),
  "SHA256SUMS yuklab olinmoqda" xabari va tizim bildirishnomasi bilan.
  Topilma: yuklab olishdan keyin tab manzili yuklab olish havolasi bo'lib
  qolar va sessiya tiklanganda fayl qayta yuklanardi — endi sahifa o'z
  manzilini qayta aytadi, sahifasiz tab `about:blank` bo'ladi;
  qayta ishga tushirishda yuklanmasligi tekshirildi.

Telefondagi Android System WebView 103 (2022) — GitHub'ning yangi
JavaScript'i unda ishlamaydi (`Promise.withResolvers`); Play Market'dan
yangilash kerak. Sinov fayllari va ma'lumotlari o'chirildi.

## B8.2 — Bek ilovalari bosh ekranga

Egasining so'rovi (2026-12-10): "ilova sifatida chiqarishchi?" →
tanlovi: "Bek ilovalari bosh ekranga" (desktopdagi "Ish stoliga
chiqarish"ning telefondagisi).

**Holati (2026-12-10): yopildi.**

- **Yadro:** telefonda (`Window::set_phone`) menyudagi va boshlang'ich
  sahifadagi ilova varag'idagi band "Bosh ekranga qoʻshish" deydi va
  `Effect::AddToHome(Launcher)` beradi (tab yopilmaydi; desktopdagi
  `.desktop` fayl yozilmaydi). `Launcher::tint`/`letter` — ikonka rangi va
  harfi, start sahifadagidek. `AppWindow::field_kind`. Test: telefonda
  Counter'ning menyusi `AddToHome` beradi, tabi qoladi.
- **Android:** yorliq tizimning pinned shortcut'i (`Shortcuts.java`):
  adaptive ikonka — rangi va oq harfi; bosilganda `OPEN_APP` intent'i
  brauzerni o'sha ilovaga ochadi. Brauzer bitta activity (android-activity
  bir jarayonda ikki activity'ni ko'tarmaydi), shuning uchun ilova o'sha
  oynada "yolg'iz" ko'rsatiladi (`shell/own.rs`, yadroning `AppWindow`i):
  panel yo'q, status bar ostidan pastgacha ilova; Back — ilovaning o'zi,
  keyin bosh ekran; brauzer orqada o'z holicha turadi va o'z ikonkasi
  bilan qaytadi. Teginish, klaviatura, uzoq bosish menyusi, picker,
  musiqa ilovaga `OWN` (hech yaratilmaydigan tab raqami) orqali boradi.
- **Poco'da:** Kalkulyator menyudan, Seyf ilova varag'idan bosh ekranga
  qo'shildi (MIUI "yorliqlarni bosh ekranga qoʻshish" ruxsatini bir marta
  so'radi — berildi); ikonkalar start sahifadagi rangda; Kalkulyator
  ikonkasidan yolg'iz ochildi, 9 × 9 = 81; Back bosh ekranga, bek-browser
  ikonkasi brauzerni panel bilan qaytardi; Seyf yolg'iz ochilib, parol
  maydoniga maxfiy klaviatura chiqdi, yozish va uzoq bosish menyusi
  ishladi.
- **Topilma:** yuklovchining uyg'otishi Android'da boshqa hodisa bilan
  bir aylanishga tushsa `PollEvent::Wake` kelmaydi — yolg'iz ilova
  "Ilova ochilmoqda"da qolardi. Endi u har aylanishda so'raladi.

**Qilinmaganlar:** MIUI Recents'da karta "bek-browser" nomida (vazifa
sarlavhasini ko'rsatmaydi); ikkita ilova bir vaqtda alohida kartada
ochilmaydi — bitta activity.

## B9 — Bek Store: alohida do'kon dasturi

Egasining so'rovi (2026-12-16): "browser o'rniga mobile va desktop uchun
alohida bek-store chiqarib ber, aynan google play store, microsoft store,
ubuntu app center va hokazolar kabi zamonaviy dizayn bilan".

- **Do'konning sahifalari** — `store-app/`: Bek UI widget'lari bilan bitta
  Bek ilovasi, kompyuterda yon menyuli, telefonda pastki menyuli: bosh sahifa
  (almashadigan banner, javonlar), toifalar, qidiruv, ilova sahifasi (rasmlar,
  tavsif, yangiliklar, ruxsatlar va ularni qaytarib olish, shunga o'xshashlar),
  kutubxona (yangilanishlar, hammasini yangilash). En/uz/ru, yorug' va
  qorong'i. Yig'ilgani `crates/browser/assets/store.wasm`da
  (`cargo xtask store-app`).
- **bek-sdk:** repozitoriy indeksida ilova sahifasi va do'konning old sahifasi
  (`package::page`; `bek-app index` ularni `pages/` va `front/`dan o'qiydi,
  har rasm SHA-256 bilan), `store` interfeysida sahifalar, rasmlar,
  o'rnatish foizi, ruxsatlar, ochish; preview va headless testlarda soxta
  do'kon (`--store`). Faqat qo'shildi: eski ilovalar va eski brauzerlar
  o'zgarishsiz ishlaydi.
- **Yadro:** `store_window.rs` (do'kon bilan ilovasi orasida), rasmlar
  (`store/pictures.rs`: 6 oqim, keshda SHA-256 bilan), yuklanish foizi,
  oxirgi indeks keshda — internetsiz ham do'kon ochiladi. O'rnatilgan ilova
  kompyuter menyusiga o'z ikonkasi bilan o'zi qo'shiladi.
- **Linux:** `crates/desk` — ilova oynasi WebKit'siz (brauzer ham undan
  foydalanadi); `crates/bek-store` — `bek-store` dasturi, `.deb`, Flatpak,
  `install.sh --store`. Ilovalari va ma'lumotlari brauzerniki bilan bir joyda.
- **Android:** shu crate'dan ikkinchi APK, `io.github.bek_family.store`
  (`cargo xtask apk --store`).
- **Topilma:** rasmlarni ilovaning `update`i ichida ochish sekin mashinada
  vaqt chegarasidan oshib, ilovani to'xtatardi; endi ular yadroning oqimlarida
  ochilib, ekrandagi o'lchamiga keltirib beriladi.
- **Egasining tanbehlari (2026-12-16, telefonda):**
  - *30 Hz.* Har kadrda butun ekran (13 MB) protsessorda noldan chizilardi.
    Endi `page::Drawn` faqat o'zgarganini chizadi, sahifani esa videokarta
    saqlaydi va suradi (`crates/android/src/gpu.rs`, EGL + GLES 3): kadrga
    2 ms chizish, 0,4 ms yuborish; siljish 14–15 dan 117 kadr/s ga chiqdi.
  - *Kirganda eski ko'rinish.* Indeks kelmasdan o'rnatilgan ilova harfi bilan
    ro'yxatda chiqardi. Endi ikonkali boshlanish ekrani, keyin sahifa
    shaklidagi yuklanish bloklari.
  - *Har tomonga siljish.* Barmoq birinchi harakatidagi yo'nalishga
    qulflanadi (`page::Way`); konteyner faqat `overflow`i aytgan o'qda suriladi.
  - *Oxirida to'xtamaslik.* Zich ekran uchun katta olingan rasm qutisidan
    tashqariga "sig'magan" deb hisoblanardi; tuzatildi (bek-dom), testi bor.
  - *Tugmalar tarqoq.* O'rnatish/Ochish, bosh ekran va O'chirish bir joyda.
  - Saboq: dizayn 1 zichlikda emas, telefonnikida ham ko'riladi
    (`bek-preview --density 325`), va telefonda o'zim ochib ko'rmasdan "tayyor"
    demayman.
- **0.1.0 release (2026-12-16):**
  https://github.com/bek-family/store/releases/tag/v0.1.0 —
  `bek-store_0.1.0_amd64.deb`, `bek-store-0.1.0.apk`, `SHA256SUMS`. APK
  bek-family'ning doimiy kaliti bilan imzolangan (`cargo xtask apk --store
  --release`; kalit repoda emas). `.deb` toza `ubuntu:26.04` konteynerida,
  APK toza Android 14 emulyatorida: do'kon ochildi, Ob-havo o'rnatilib
  ochildi, telefonda bosh ekranga qo'yildi.
