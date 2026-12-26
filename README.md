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

- Schede: riordino, clic centrale per chiudere, menu con il tasto destro, elenco (`Ctrl+Maiusc+A`), riapertura, sessione ripresa all'avvio. Un link aperto con `Ctrl` o con la rotella resta dietro.
- Barra unica per indirizzi e ricerche, con suggerimenti da preferiti e cronologia; il tasto destro ha anche “Incolla e vai”.
- Al primo avvio, una pagina breve porta qui con un clic i preferiti di Chrome o Edge: legge solo i loro file dei preferiti e non li modifica.
- Preferiti (importa ed esporta il file HTML di qualsiasi browser), cronologia giorno per giorno, download, stampa, strumenti di sviluppo. Quello che togli da un elenco si può rimettere subito.
- L'ingrandimento (`Ctrl` con `+`, `-` e `0`) viene ricordato per ogni sito.
- Se chiudi durante un download, lo dice prima.
- `F1` apre l'aiuto: le risposte alle domande più comuni e tutte le scorciatoie.
- Finestre private: niente cronologia, cookie o dati su disco.
- Blocco delle principali reti pubblicitarie e di tracciamento, anche nelle finestre private. Un sito che non funziona si esclude dalle Impostazioni.
- Schede ferme sospese dopo 5 minuti e poi scaricate, mai se vi trovano testo scritto o se suonano.
- La memoria usata è sempre nella barra; un clic mostra quanto pesa la finestra e quanto il motore.

Le scorciatoie sono quelle di Chrome ed Edge. `Maiusc+Esc` apre la pagina Memoria.

Si usa tutto anche senza mouse: `F6` passa dalla pagina alle schede, alla barra e di nuovo alla pagina (`Maiusc+F6` al contrario), le frecce si muovono lì dentro, `Invio` o `Spazio` premono, `Esc` torna alla pagina, `F10` apre il menu. L'indirizzo è `Ctrl+L`. Schede e pulsanti hanno un nome per i lettori di schermo; la finestra segue i temi a contrasto e la dimensione del testo scelti in Windows.

## Quanta memoria usa

Misurata il 26 dicembre 2026 su un PC con Windows 11 e 8 GB: memoria privata di tutti i processi, profili nuovi, le stesse quattro pagine (`tests\memory.ps1`). Una seconda misura, con una compilazione in corso, si scosta di meno del 6%.

| | HASTE Browser | Chrome |
|---|---|---|
| Finestra vuota | 3 MB | 358 MB |
| 4 pagine aperte | 390 MB | 406 MB |
| Riaperto con le stesse 4 schede | 202 MB | non misurato |

Con le pagine aperte pesa quanto Chrome, perché il motore è lo stesso: il guadagno sta nelle schede non ancora caricate e in quelle scaricate. Sospenderne tre su quattro le ferma, ma da solo ha liberato appena 4 MB. L'EXE pesa 967 KB.

## Limiti

- **Il motore è Chromium** (WebView2, aggiornato da Microsoft). La finestra pesa pochi megabyte, le pagine quanto altrove: il risparmio viene dalle schede scaricate o non ancora caricate.
- **Niente estensioni.** Il motore può caricarle, ma senza pulsanti né finestre, e le ignora nelle finestre private.
- **La lista dei blocchi è breve** (circa cento reti), non è EasyList: qualche annuncio passa.
- **Una scheda sospesa non riceve notifiche**; una scaricata perde la cronologia avanti/indietro.
- **Chiudere una scheda non chiede conferma**, nemmeno se il sito vorrebbe.
- **Il testo scritto** in componenti che il sito tiene chiusi (rari) non si vede: quella scheda potrebbe essere scaricata lo stesso.
- **La sessione salvata** è quella della prima finestra; quelle aperte con Ctrl+N non vengono riprese.
- **Le password** si possono salvare ma non rivedere né importare.
- **I lettori di schermo** trovano nomi, stati e comandi di schede e pulsanti e il nome del campo dell'indirizzo (provato con UI Automation); nessuno ha ancora usato la finestra ascoltandola.
- Solo in italiano, solo Windows x64. L'EXE non è firmato.

## Prove

```powershell
cargo test
node tests\e2e.mjs target\release\haste-browser.exe     # il browser vero, senza usare mouse e tastiera
powershell -File tests\a11y.ps1 -Exe target\release\haste-browser.exe   # nomi, tastiera e lettore di schermo
powershell -File tests\memory.ps1 -Kind haste -Exe target\release\haste-browser.exe
```

Com'è fatto e perché: [docs/architecture.md](docs/architecture.md). Aspetto: [DESIGN.md](DESIGN.md).
