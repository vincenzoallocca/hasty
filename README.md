<h1 align="center">
  <img src="docs/img/banner.png" alt="Hasty, il browser per Windows 11 pensato per i PC con poca memoria" width="100%">
</h1>

<p align="center">
  <a href="https://github.com/vincenzoallocca/hasty/releases/latest"><img src="https://img.shields.io/github/v/release/vincenzoallocca/hasty?label=versione&color=d4200a&style=flat-square" alt="Ultima versione"></a>
  <img src="https://img.shields.io/badge/Windows%2011-x64-0a0a0a?style=flat-square" alt="Windows 11 x64">
  <img src="https://img.shields.io/badge/scritto%20in-Rust-0a0a0a?style=flat-square" alt="Scritto in Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licenza-MIT-0a0a0a?style=flat-square" alt="Licenza MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/vincenzoallocca/hasty/releases/latest"><b>Scarica</b></a> ·
  <a href="#avvio">Avvio</a> ·
  <a href="#quanta-memoria-usa">Memoria</a> ·
  <a href="#cosa-fa">Cosa fa</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="#limiti">Limiti</a> ·
  <a href="#aiuto-e-segnalazioni">Aiuto</a> ·
  <a href="#sviluppo">Sviluppo</a>
</p>

Hasty è una finestra nativa scritta in Rust intorno a WebView2, il motore web che Windows ha già. È un solo file da circa 2,4 MB: non si installa, non chiede un account e mostra sempre quanta memoria sta usando.

![Hasty con tre schede aperte: due aspettano senza essere caricate, la terza mostra una pagina di Wikipedia](docs/img/page.png)

> [!NOTE]
> Hasty è alla versione 0.1. Naviga davvero e i controlli automatici coprono l'uso di ogni giorno, ma è un progetto giovane: tieni a portata di mano anche il tuo browser attuale.

## Avvio

Serve Windows 11 a 64 bit. Il motore web, WebView2, c'è già; se manca, Hasty propone di installarlo con il programma di Microsoft. Windows 10 dovrebbe andare, ma non è provato.

1. Scarica `hasty.exe` dall'[ultima versione](https://github.com/vincenzoallocca/hasty/releases/latest).
2. Aprilo. Il file non è firmato, quindi Windows può mostrare un avviso.
3. Per controllare che sia l'originale, confronta la sua impronta con quella pubblicata accanto al file:

```powershell
Get-FileHash hasty.exe
```

**Per aggiornare**, chiudi Hasty e sostituisci il file: i tuoi dati restano.

**Per toglierlo**, elimina l'EXE e la cartella `%LOCALAPPDATA%\Hasty`. Se lo avevi messo fra i browser di Windows, toglilo prima dalle Impostazioni di Hasty.

## Quanta memoria usa

<img src="docs/img/memoria.svg" alt="Memoria usata in MB. Finestra vuota: Hasty 145, Chrome 354. Quattro pagine aperte: Hasty 422, Chrome 420. Le stesse quattro schede riaperte: Hasty 211, Chrome 451." width="100%">

**Appena aperto, e quando riapri le schede di ieri, usa meno della metà della memoria di Chrome.** Riaprendo la sessione Hasty carica solo la scheda che guardi, e le altre aspettano; Chrome le ricarica tutte. Con le stesse pagine aperte i due si equivalgono, perché il motore è lo stesso.

<img src="docs/img/finestra.svg" alt="Memoria di Hasty 0.1.9 in MB. La finestra ne usa fra 10 e 14. In totale, con il motore web: 145 con la finestra vuota, 422 con quattro pagine, 211 riaprendo le stesse quattro schede." width="100%">

<details>
<summary><b>I numeri in tabella, e come sono stati misurati</b></summary>

<br>

| Memoria privata, media (minimo–massimo) | Hasty 0.1.9 | Chrome 159 |
|---|---:|---:|
| Finestra vuota | 145 MB (144–147) | 354 MB (313–384) |
| 4 pagine aperte | 422 MB (411–431) | 420 MB (410–438) |
| Le stesse 4 schede, riaperte | 211 MB (210–214) | 451 MB (440–467) |

- **Dove:** un PC con Windows 11 e 8 GB, 30 dicembre 2026. Tre misure per Chrome e quattro per Hasty, nello stesso giorno ma non insieme, con profili nuovi e le stesse quattro pagine. Una quinta misura di Hasty (179, 453 e 264 MB) è fuori dalla media: c'era un secondo processo di Hasty dall'inizio, e non è più successo.
- **Che cosa:** la memoria privata di tutti i processi, finestra e motore insieme, con il blocco della pubblicità acceso e le liste già scaricate. La parte della finestra viene dalle stesse misure. Con pagine aperte la 0.1.9 usa qualche megabyte in più della 0.1.8 per ogni pagina, perché ora il blocco c'è su tutte: prima su alcune mancava.
- **Chrome** è misurato come arriva, con le estensioni che Google include. Spegnendole, in una sola misura di prima della 0.1.5, ha usato 307, 404 e 415 MB.
- **Indietro immediato** c'è solo scegliendo “Prestazioni”: le ultime due pagine restano pronte per due minuti e intanto possono occupare circa 85 MB in più, non compresi qui sopra.
- **Sospendere le schede** le ferma, ma da solo libera pochi megabyte: il guadagno viene da quelle scaricate o non ancora caricate.

Per rifare la misura:

```powershell
powershell -File tests\memory.ps1 -Kind hasty -Exe hasty.exe
powershell -File tests\memory.ps1 -Kind chrome -Exe "C:\Program Files\Google\Chrome\Application\chrome.exe"
```

</details>

### Quanto pesa il file

<img src="docs/img/peso.svg" alt="Peso su disco in MB. Hasty 2,4, Firefox 362, Chrome 531. Il motore WebView2, che Windows 11 ha già, non è contato per Hasty." width="100%">

Hasty è leggero perché usa il motore che Windows 11 ha già. Sul PC di prova WebView2 occupa 952 MB, con o senza Hasty; Firefox e Chrome invece portano il proprio. Per loro è contata la cartella del programma, senza i dati personali.

## Cosa fa

### Una barra sola

Indirizzi e ricerche stanno nello stesso campo, con suggerimenti da preferiti, pagine viste, ricerche già fatte e motore di ricerca. Il nome di un sito già visto si completa da solo mentre lo scrivi: `Canc` toglie la parte aggiunta, `Ctrl+Z` riporta l'indirizzo di prima. Il tasto destro ha anche "Incolla e vai".

![La barra completa "git" in "github.com", con la parte aggiunta selezionata](docs/img/bar.png)

### La memoria sempre in vista

Il numero nella barra è la memoria in uso. Un clic apre la pagina che la spiega: quanto pesa la finestra, quanto il motore, quali schede sono caricate.

![La pagina Memoria, con il peso della finestra e di ogni parte del motore](docs/img/memory.png)

Le schede che non guardi vengono sospese dopo 5 minuti e poi scaricate, prima se la memoria del computer sta finendo e cominciando da quella che non guardi da più tempo. Mai se suonano o usano microfono, fotocamera, schermo, una chiamata o un video in finestra; mai scaricate se ci hai scritto. Una scheda scaricata torna allo stesso punto della pagina, con Indietro e Avanti.

### Chiaro, scuro e privato

La finestra prende il colore dello sfondo del desktop, chiara o scura come Windows. Una finestra privata è rosso scuro in entrambi i temi, così non la confondi con una normale.

| Tema chiaro | Finestra privata |
|---|---|
| ![La pagina iniziale nel tema chiaro](docs/start.png) | ![Una finestra privata, rosso scuro](docs/img/private.png) |

### Tutto il resto

| Che cosa | Come funziona |
|---|---|
| **Schede** | Riordino, chiusura con il clic centrale, menu con il tasto destro, elenco (`Ctrl+Maiusc+A`), riapertura, sessione ripresa all'avvio. Un link aperto con `Ctrl` o con la rotella resta dietro. |
| **Password** | Le salva, le scrive da solo nei siti, le cerchi e le modifichi nella pagina Password. Si importano con un clic da Firefox e, dove il browser lo permette, da Chrome, Edge, Brave e Opera; altrimenti da un file CSV. |
| **Uso della memoria** | Tre modi, nelle Impostazioni. “Equilibrato” è quello di partenza; “Risparmio” scarica prima le schede ferme; “Prestazioni” le tiene pronte e, con Indietro, mostra subito le ultime due pagine com'erano, grazie a una funzione ancora sperimentale del motore. |
| **Preferiti** | Al primo avvio arrivano con un clic da Chrome o Edge, senza modificare i loro file. Importa ed esporta il file HTML di qualsiasi browser. |
| **Pubblicità** | Ferma annunci, tracciatori e finestre pubblicitarie, anche nelle finestre private, con le liste di EasyList e uBlock Origin aggiornate ogni giorno. Toglie anche i riquadri vuoti. Lo scudo nella barra (`Ctrl+Maiusc+B`) dice quante richieste ha fermato e lo spegne su un sito o ovunque. |
| **Link più pronti** | La pagina comincia ad arrivare quando premi il link, non quando lasci il tasto. Vale per i siti `https`; i link come "Esci" aspettano il clic. |
| **Link puliti** | Toglie dagli indirizzi i codici che servono solo a seguirti, come `utm_source` e `fbclid`: quando li copi dalla barra, li scrivi o premi un link. Si spegne dalle Impostazioni. |
| **Niente doppioni** | Se scrivi un indirizzo già aperto in un'altra scheda, puoi andare a quella invece di caricarlo due volte. |
| **Pagine sparite** | Se una pagina non c'è più, un pulsante cerca la copia salvata su Internet Archive. Finché non lo premi, non parte niente. |
| **Pagine bloccate** | "Sblocca tasto destro e copia", nel menu, li ridà sui siti che li tolgono, finché non ricarichi. |
| **Video** | `Ctrl+Maiusc+.` e `Ctrl+Maiusc+,` li accelerano o rallentano, da 0,25× a 4×, anche dentro gli articoli. |
| **Permessi** | Fotocamera, microfono, posizione e notifiche: ogni sito deve chiedere. Le risposte si rivedono dalle Impostazioni. |
| **Niente perso** | Avvisa se chiudi durante un download o una pagina con modifiche non salvate. Quello che togli da un elenco si può rimettere subito. |
| **Cartelle** | Se sul PC c'è [RustExplorer](https://github.com/vincenzoallocca/RustExplorer), a fine download un pulsante apre lì la cartella, con il file già scelto. L'elenco dei download è del motore di Microsoft e usa sempre Esplora file. |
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

### Dalla riga di comando

```powershell
.\hasty.exe haste.it            # apre l'indirizzo, in una scheda della finestra già aperta se c'è
.\hasty.exe --private           # finestra privata
.\hasty.exe --profile=Lavoro    # un altro profilo, con cookie e preferiti suoi
.\hasty.exe --data=D:\cartella  # un'altra cartella per i dati
```

## Privacy

- **Nessun account, nessuna sincronizzazione, nessuna telemetria di Hasty.** I dati stanno in `%LOCALAPPDATA%\Hasty`.
- **Suggerimenti:** le parole scritte nella barra vanno al motore di ricerca scelto, senza cookie. Un indirizzo completo non viene inviato, e la funzione si spegne dalle Impostazioni.
- **Finestre private:** niente cronologia, cookie o dati su disco, e nessun suggerimento chiesto al motore di ricerca. I file scaricati restano.
- **Blocco della pubblicità:** una volta al giorno Hasty scarica le liste dai siti di EasyList, Adblock Plus e uBlock Origin, senza dire quali pagine apri.
- **Link:** quando premi un link `https`, la richiesta al sito parte subito, anche se poi lasci il tasto altrove.
- **Pagine sparite:** l'indirizzo va a Internet Archive solo se premi il pulsante.
- **Password:** restano sul PC, chiuse con il tuo account di Windows. Il file non si apre su un altro PC o con un altro account.

## Limiti

- **Solo in italiano, solo Windows x64.** L'EXE non è firmato.
- **Niente estensioni.** Il motore può caricarle, ma senza pulsanti né finestre, e le ignora nelle finestre private.
- **Nessun blocco ferma tutto.** Al primo avvio, finché le liste non arrivano, valgono solo le cento reti più grandi. Le regole che riscrivono il codice o le intestazioni delle pagine, o ripuliscono gli indirizzi, non sono applicate. YouTube cambia spesso: un annuncio può tornare finché le liste non si aggiornano, e aprendo una playlist il primo video può farsi aspettare circa 6 secondi. Acceso, il blocco aggiunge fra 6 e 17 MB di memoria, già compresi nel confronto qui sopra.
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

## Aiuto e segnalazioni

- **Dentro Hasty:** `F1` apre le risposte alle domande più comuni e tutte le scorciatoie.
- **Qualcosa non va?** [Apri una segnalazione](https://github.com/vincenzoallocca/hasty/issues/new) con il sito, che cosa è successo e la versione di Hasty (tasto destro sul file, Proprietà, Dettagli). Le segnalazioni sono pubbliche: non scrivere password o altri dati personali.
- **Vuoi proporre una modifica?** Apri prima una segnalazione, così se ne parla prima di scrivere il codice.

Hasty è creato e mantenuto da [Vincenzo Allocca](https://github.com/vincenzoallocca).

## Sviluppo

Servono [Rust](https://rustup.rs) e i Visual Studio Build Tools (C++).

```powershell
cargo build --release
.\target\release\hasty.exe
cargo build --profile prova   # per provare una modifica: 2 secondi invece di 40, in target\prova
```

I controlli provano il browser vero, con profili temporanei e senza usare mouse e tastiera:

```powershell
cargo test
node tests\all.mjs target\release\hasty.exe     # tutti quelli qui sotto insieme, tranne le due misure finali: circa tre minuti, serve la rete
node tests\e2e.mjs target\release\hasty.exe     # le funzioni principali
node tests\use.mjs target\release\hasty.exe     # l'uso di ogni giorno e i casi limite: qualche minuto
node tests\faults.mjs target\release\hasty.exe  # il motore che cade o si ferma: un minuto
node tests\shield.mjs target\release\hasty.exe web   # il blocco della pubblicità: serve la rete
node tests\sites.mjs target\release\hasty.exe   # una dozzina di siti veri: serve la rete
powershell -File tests\a11y.ps1 -Exe target\release\hasty.exe   # nomi, tastiera e lettore di schermo
node tests\bench.mjs target\release\hasty.exe   # tempi, memoria e CPU, con pagine sue: circa otto minuti
powershell -File tests\memory.ps1 -Kind hasty -Exe target\release\hasty.exe
```

| Documento | Contenuto |
|---|---|
| [docs/architecture.md](docs/architecture.md) | com'è fatto e perché |
| [DESIGN.md](DESIGN.md) | colori, caratteri, movimento |
| [PRODUCT.md](PRODUCT.md) | per chi è e che cosa non vuole essere |

## Licenza

[MIT](LICENSE): puoi usare, modificare e distribuire Hasty liberamente, conservando la nota di copyright.

Il confronto con le liste è di [adblock-rust](https://github.com/brave/adblock-rust) di Brave (MPL 2.0), usato senza modifiche. Le liste non sono dentro Hasty: le scarica da [EasyList](https://easylist.to/) e [uBlock Origin](https://github.com/uBlockOrigin/uAssets), con le loro licenze. La tabella dei domini viene dalla [Public Suffix List](https://publicsuffix.org/) (MPL 2.0).

<sub>Nella prima immagine: la voce [Vesuvio](https://it.wikipedia.org/wiki/Vesuvio) di Wikipedia, testo con licenza CC BY-SA.</sub>
