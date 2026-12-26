# HASTE Browser

Un browser per Windows 11 pensato per i PC con poca memoria: una finestra nativa in Rust, un solo file, intorno al motore web che Windows ha già.

![La pagina iniziale](docs/start.png)

> Versione 0.1: naviga davvero e i controlli automatici passano, ma non è ancora provato nell'uso di tutti i giorni. Tieni il tuo browser attuale.

## Avvio

Serve [Rust](https://rustup.rs) con i Visual Studio Build Tools (C++).

```powershell
cargo build --release
.\target\release\haste-browser.exe
```

Non si installa: i dati stanno in `%LOCALAPPDATA%\HASTE Browser`, ed eliminando quella cartella e l'EXE non resta altro.

| Opzione | Effetto |
|---|---|
| `haste-browser.exe haste.it` | apre l'indirizzo |
| `--private` | finestra privata |
| `--profile=Lavoro` | un altro profilo, con cookie e preferiti suoi |
| `--data=D:\cartella` | un'altra cartella per i dati |

## Cosa fa

- Schede: riordino, clic centrale per chiudere, riapertura, sessione ripresa all'avvio.
- Barra unica per indirizzi e ricerche, con suggerimenti da preferiti e cronologia.
- Preferiti (importa ed esporta il file HTML di qualsiasi browser), cronologia, download, stampa, zoom, strumenti di sviluppo.
- Finestre private: niente cronologia, cookie o dati su disco.
- Blocco delle principali reti pubblicitarie e di tracciamento, anche nelle finestre private.
- Schede ferme sospese dopo 5 minuti e poi scaricate, mai se vi trovano testo scritto o se suonano.
- La memoria usata è sempre nella barra; un clic mostra quanto pesa la finestra e quanto il motore.

Le scorciatoie sono quelle di Chrome ed Edge. `Maiusc+Esc` apre la pagina Memoria.

Si usa tutto anche senza mouse: `F6` passa dalla pagina alle schede, alla barra e di nuovo alla pagina (`Maiusc+F6` al contrario), le frecce si muovono lì dentro, `Invio` o `Spazio` premono, `Esc` torna alla pagina, `F10` apre il menu. L'indirizzo è `Ctrl+L`. Schede e pulsanti hanno un nome per i lettori di schermo; la finestra segue i temi a contrasto e la dimensione del testo scelti in Windows.

<!-- misure -->

## Limiti

- **Il motore è Chromium** (WebView2, aggiornato da Microsoft). La finestra pesa pochi megabyte, le pagine quanto altrove: il risparmio viene dalle schede sospese e non caricate.
- **Niente estensioni.** Il motore può caricarle, ma senza pulsanti né finestre, e le ignora nelle finestre private.
- **La lista dei blocchi è breve** (circa cento reti), non è EasyList: qualche annuncio passa.
- **Una scheda sospesa non riceve notifiche**; una scaricata perde la cronologia avanti/indietro.
- **Chiudere una scheda non chiede conferma**, nemmeno se il sito vorrebbe.
- **Il testo scritto** in componenti che il sito tiene chiusi (rari) non si vede: quella scheda potrebbe essere scaricata lo stesso.
- **La sessione salvata** è quella della prima finestra; quelle aperte con Ctrl+N non vengono riprese.
- **Le password** si possono salvare ma non rivedere né importare.
- **I lettori di schermo** trovano nomi, stati e comandi di schede e pulsanti (provato con UI Automation), ma il campo dell'indirizzo non dice ancora il suo nome, e nessuno ha ancora usato la finestra ascoltandola.
- Solo in italiano, solo Windows x64. L'EXE non è firmato.

## Prove

```powershell
cargo test
node tests\e2e.mjs target\release\haste-browser.exe     # il browser vero, senza usare mouse e tastiera
powershell -File tests\a11y.ps1 -Exe target\release\haste-browser.exe   # nomi, tastiera e lettore di schermo
powershell -File tests\memory.ps1 -Kind haste -Exe target\release\haste-browser.exe
```

Com'è fatto e perché: [docs/architecture.md](docs/architecture.md). Aspetto: [DESIGN.md](DESIGN.md).
