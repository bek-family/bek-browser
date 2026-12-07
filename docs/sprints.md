# bek-browser — sprintlar

Reja: `docs/plan.md`. Har sprint tugagach "Ochiq qolganlar" bo'sh bo'lishi
kerak: yarim qolgan ish keyingi sprintga o'tmaydi.

**Joriy sprint: B1.**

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
| B1-3 | ← → ⟳, menyu; oynani sudrash, yig'ish, kattalashtirish, yopish |
| B1-4 | Hover va kursor (bek-page'ga sichqoncha harakati) |
| B1-5 | Tugmalar: Ctrl+T/W/L/Tab/Shift+Tab, Alt+←/→, F5, Ctrl+R, Ctrl+1…9 |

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

## B3 — Native tablar

**Maqsad:** `.wasm` ilova tabda, sayt kabi ochiladi.

| ID | Ish |
|---|---|
| B3-1 | Ilova tabda: apphost, bek-page; fayldan va URL'dan |
| B3-2 | Sichqoncha, g'ildirak, klaviatura, matn, hover |
| B3-3 | Yashirin native tab kadr olmaydi; dvigatel keshi (Python ilova bir marta kompilyatsiya qilinadi) |
| B3-4 | Keng oyna: ilova o'z kengligida, o'rtada; desktopga mos sozlamalar (mavzu, til, matn o'lchami) |
| B3-5 | HiDPI va zoom: panel va native sahifa qurilma piksellarida chiziladi (bek-page'ga masshtab); Ctrl +/−/0 |

## B4 — Store va boshlang'ich sahifa

| ID | Ish |
|---|---|
| B4-1 | Registry: format, joyi, yuklash |
| B4-2 | O'rnatish, yangilash, o'chirish; SHA-256 va imzo |
| B4-3 | Ilova ruxsatlari sahifasi |
| B4-4 | Boshlang'ich sahifa: store, o'rnatilganlar, so'nggi saytlar |
| B4-5 | `<link rel="bek-app">` ko'prigi: manzil satrida "Ilova sifatida ochish" |

## B5 — Brauzer asoslari

| ID | Ish |
|---|---|
| B5-1 | Tarix va manzil satrida takliflar |
| B5-2 | Xatcho'plar |
| B5-3 | Sessiyani tiklash |
| B5-4 | Sozlamalar: qidiruv tizimi, mavzu, til, ma'lumotlarni tozalash |
| B5-5 | Maxfiy oyna |
| B5-6 | Reklama va kuzatuvchilarni to'sish (WebKit content filter) |

## B6 — Tarqatish

| ID | Ish |
|---|---|
| B6-1 | `.deb` va Flatpak |
| B6-2 | Standart brauzer bo'lish; ikon; `.desktop` |
| B6-3 | Yangilanishni tekshirish |
| B6-4 | README, qo'llanma |

## B7 — Windows (keyin)

WebView2, Win32 oyna, installer. Yadro va panel o'zgarmaydi, faqat old qism
yoziladi.
