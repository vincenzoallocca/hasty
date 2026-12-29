<p align="center">
  <img src="docs/img/banner.png" alt="Hasty, il browser per Windows 11 pensato per i PC con poca memoria" width="100%">
</p>

<p align="center">
  <a href="https://github.com/vincenzoallocca/hasty/releases/latest"><img src="https://img.shields.io/github/v/release/vincenzoallocca/hasty?label=versione&color=d4200a&style=flat-square" alt="Ultima versione"></a>
  <img src="https://img.shields.io/badge/Windows%2011-x64-0a0a0a?style=flat-square" alt="Windows 11 x64">
  <img src="https://img.shields.io/badge/scritto%20in-Rust-0a0a0a?style=flat-square" alt="Scritto in Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licenza-MIT-0a0a0a?style=flat-square" alt="Licenza MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/vincenzoallocca/hasty/releases/latest"><b>Scarica</b></a> ·
  <a href="#cosa-fa">Cosa fa</a> ·
  <a href="#quanta-memoria-usa">Memoria</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#limiti">Limiti</a> ·
  <a href="#sviluppo">Sviluppo</a>
</p>

Hasty è una finestra nativa scritta in Rust intorno a WebView2, il motore web che Windows ha già. È un solo file da circa 900 KB: non si installa, non chiede un account e mostra sempre quanta memoria sta usando.

![Hasty con tre schede aperte: due aspettano senza essere caricate, la terza mostra una pagina di Wikipedia](docs/img/page.png)

> [!NOTE]
> Hasty è alla versione 0.1. Naviga davvero e i controlli automatici coprono l'uso di ogni giorno, ma è un progetto giovane: tieni a portata di mano anche il tuo browser attuale.

## Avvio

1. Scarica `hasty.exe` dall'[ultima versione](https://github.com/vincenzoallocca/hasty/releases/latest).
2. Aprilo. Il file non è firmato, quindi Windows può mostrare un avviso.
3. Per controllare che sia l'originale, confronta la sua impronta con quella pubblicata accanto al file:

```powershell
Get-FileHash hasty.exe
```

**Per aggiornare**, chiudi Hasty e sostituisci il file: i tuoi dati restano.

**Per toglierlo**, elimina l'EXE e la cartella `%LOCALAPPDATA%\Hasty`. Se lo avevi messo fra i browser di Windows, toglilo prima dalle Impostazioni di Hasty.

## Cosa fa

### Una barra sola

Indirizzi e ricerche stanno nello stesso campo, con suggerimenti da preferiti, pagine viste, ricerche già fatte e motore di ricerca. Il nome di un sito già visto si completa da solo mentre lo scrivi: `Canc` toglie la parte aggiunta, `Ctrl+Z` riporta l'indirizzo di prima. Il tasto destro ha anche "Incolla e vai".

![La barra completa "git" in "github.com", con la parte aggiunta selezionata](docs/img/bar.png)

### La memoria sempre in vista

Il numero nella barra è la memoria in uso. Un clic apre la pagina che la spiega: quanto pesa la finestra, quanto il motore, quali schede sono caricate.

![La pagina Memoria, con il peso della finestra e di ogni parte del motore](docs/img/memory.png)

Le schede che non guardi vengono sospese dopo 5 minuti e poi scaricate. Mai se suonano o usano microfono, fotocamera, schermo, una chiamata o un video in finestra; mai scaricate se ci hai scritto. Una scheda scaricata torna allo stesso punto della pagina, con Indietro e Avanti.

### Chiaro, scuro e privato

Una finestra privata è rosso scuro in entrambi i temi, così non la confondi con una normale.

| Tema chiaro | Finestra privata |
|---|---|
| ![La pagina iniziale nel tema chiaro](docs/start.png) | ![Una finestra privata, rosso scuro](docs/img/private.png) |

### Tutto il resto

| | |
|---|---|
| **Schede** | Riordino, chiusura con il clic centrale, menu con il tasto destro, elenco (`Ctrl+Maiusc+A`), riapertura, sessione ripresa all'avvio. Un link aperto con `Ctrl` o con la rotella resta dietro. |
| **Password** | Le salva, le scrive da solo nei siti, le cerchi e le modifichi nella pagina Password. Si importano con un clic da Firefox e, dove il browser lo permette, da Chrome, Edge, Brave e Opera; altrimenti da un file CSV. |
| **Preferiti** | Al primo avvio arrivano con un clic da Chrome o Edge, senza modificare i loro file. Importa ed esporta il file HTML di qualsiasi browser. |
| **Pubblicità** | Blocca le principali reti pubblicitarie e di tracciamento, anche nelle finestre private. Un sito che non funziona si esclude dalle Impostazioni. |
| **Permessi** | Fotocamera, microfono, posizione e notifiche: ogni sito deve chiedere. Le risposte si rivedono dalle Impostazioni. |
| **Niente perso** | Avvisa se chiudi durante un download o una pagina con modifiche non salvate. Quello che togli da un elenco si può rimettere subito. |
| **Ogni giorno** | Cronologia giorno per giorno, download, stampa, strumenti di sviluppo, ingrandimento ricordato per ogni sito. |
| **Predefinito** | Un pulsante nelle Impostazioni lo mette fra i browser di Windows, solo per il tuo utente. Un altro lo toglie. |

### Tastiera e accessibilità

Le scorciatoie sono quelle di Chrome ed Edge; `F1` apre l'aiuto con l'elenco completo.

| Tasto | Effetto |
|---|---|
| `Ctrl+L` | va all'indirizzo |
| `F6` / `Maiusc+F6` | passa fra pagina, schede e barra, avanti o indietro |
| `Frecce`, poi `Invio` o `Spazio` | si muove fra schede e pulsanti, e li preme |
| `Esc` | torna alla pagina |
| `F10` | apre il menu |
| `Maiusc+Esc` | apre la pagina Memoria |

Schede e pulsanti hanno un nome per i lettori di schermo. La finestra segue i temi a contrasto e la dimensione del testo scelti in Windows.

### Opzioni di avvio

| Opzione | Effetto |
|---|---|
| `hasty.exe haste.it` | apre l'indirizzo, in una scheda della finestra già aperta se c'è |
| `--private` | finestra privata |
| `--profile=Lavoro` | un altro profilo, con cookie e preferiti suoi |
| `--data=D:\cartella` | un'altra cartella per i dati |

## Quanta memoria usa

Memoria privata di tutti i processi, con profili nuovi e le stesse quattro pagine, su un PC con Windows 11 e 8 GB. Misure del 26 dicembre 2026.

| | Hasty | Chrome |
|---|---:|---:|
| Finestra vuota | **143 MB** | 358 MB |
| 4 pagine aperte | **390 MB** | 406 MB |
| Riaperto con le stesse 4 schede | **202 MB** | non misurato |

La 0.1.4, rimisurata il 29 dicembre, dà 140, 391 e 207 MB.

Con le pagine aperte pesa quasi quanto Chrome, perché il motore è lo stesso. Il guadagno sta nelle schede non ancora caricate e in quelle scaricate. Sospenderle le ferma, ma da solo libera pochi megabyte.

Per rifare la misura: `tests\memory.ps1`.

## Privacy

- **Nessun account, nessuna sincronizzazione, nessuna telemetria di Hasty.** I dati stanno in `%LOCALAPPDATA%\Hasty`.
- **Suggerimenti:** le parole scritte nella barra vanno al motore di ricerca scelto, senza cookie. Un indirizzo completo non viene inviato, e la funzione si spegne dalle Impostazioni.
- **Finestre private:** niente cronologia, cookie o dati su disco, e nessun suggerimento chiesto al motore di ricerca. I file scaricati restano.
- **Password:** restano sul PC, chiuse con il tuo account di Windows. Il file non si apre su un altro PC o con un altro account.

## Limiti

- **Solo in italiano, solo Windows x64.** L'EXE non è firmato.
- **Niente estensioni.** Il motore può caricarle, ma senza pulsanti né finestre, e le ignora nelle finestre private.
- **La lista dei blocchi è breve** (circa cento reti), non è EasyList: qualche annuncio passa.
- **Chi usa il tuo account di Windows già aperto** può leggere le password salvate: Hasty non chiede il PIN prima di mostrarle.

<details>
<summary><b>Tutti gli altri limiti conosciuti</b></summary>

<br>

- **Il motore è Chromium** (WebView2, aggiornato da Microsoft). La finestra pesa pochi megabyte, le pagine quanto altrove.
- **Una scheda scaricata viene riaperta dal sito**: tornano indirizzo, punto della pagina, Indietro e Avanti, non i riquadri che scorrono dentro la pagina né i dati che il sito tiene solo finché la scheda è aperta. Riaprendo Hasty restano solo gli indirizzi.
- **Un sito a cui permetti le notifiche** non viene mai sospeso, quindi continua a occupare memoria. Gli altri, da sospesi, si fermano: anche un caricamento di file in corso.
- **L'avviso di modifiche non salvate** non si vede se lo chiede solo un riquadro di un altro sito dentro la pagina.
- **Il testo scritto** in componenti che il sito tiene chiusi (rari) non si vede: quella scheda potrebbe essere scaricata lo stesso.
- **La sessione salvata** è quella della prima finestra; quelle aperte con `Ctrl+N` non vengono riprese.
- **`Ctrl+Z` nella barra** ricorda un solo passo: dopo un completamento seguito da Backspace annulla solo il Backspace.
- **Le password di Chrome, Edge e Brave** spesso sono chiuse in modo che solo quel browser possa aprirle. Hasty non aggira questa protezione: ti guida a esportarle in un CSV e poi ti propone di eliminare il file. Lo stesso vale per un Firefox con la password principale.
- **I login dentro componenti chiusi** (shadow DOM), come quello di Reddit, non vengono riconosciuti. Non ci sono passkey né un generatore di password.
- **I lettori di schermo** trovano nomi, stati e comandi di schede e pulsanti e il nome del campo dell'indirizzo (provato con UI Automation); nessuno ha ancora usato la finestra ascoltandola.

</details>

## Sviluppo

Servono [Rust](https://rustup.rs) e i Visual Studio Build Tools (C++).

```powershell
cargo build --release
.\target\release\hasty.exe
```

I controlli provano il browser vero, con profili temporanei e senza usare mouse e tastiera:

```powershell
cargo test
node tests\e2e.mjs target\release\hasty.exe     # le funzioni principali
node tests\use.mjs target\release\hasty.exe     # l'uso di ogni giorno e i casi limite: qualche minuto
node tests\faults.mjs target\release\hasty.exe  # il motore che cade o si ferma: un minuto
node tests\sites.mjs target\release\hasty.exe   # una dozzina di siti veri: serve la rete
powershell -File tests\a11y.ps1 -Exe target\release\hasty.exe   # nomi, tastiera e lettore di schermo
powershell -File tests\memory.ps1 -Kind hasty -Exe target\release\hasty.exe
```

| Documento | Contenuto |
|---|---|
| [docs/architecture.md](docs/architecture.md) | com'è fatto e perché |
| [DESIGN.md](DESIGN.md) | colori, caratteri, movimento |
| [PRODUCT.md](PRODUCT.md) | per chi è e che cosa non vuole essere |

## Licenza

[MIT](LICENSE): puoi usare, modificare e distribuire Hasty liberamente, conservando la nota di copyright.

<sub>Nella prima immagine: la voce [Vesuvio](https://it.wikipedia.org/wiki/Vesuvio) di Wikipedia, testo con licenza CC BY-SA.</sub>
