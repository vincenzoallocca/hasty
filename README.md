# Hasty

Un browser per Windows 11 pensato per i PC con poca memoria: una finestra nativa in Rust, un solo file, intorno al motore web che Windows ha già.

![La pagina iniziale](docs/start.png)

> Versione 0.1: naviga davvero e i controlli automatici passano, ma non è ancora provato nell'uso di tutti i giorni. Tieni il tuo browser attuale.

## Avvio

Scarica `hasty.exe` dall'[ultima versione](https://github.com/vincenzoallocca/hasty/releases/latest) e aprilo. Non è firmato, quindi Windows può mostrare un avviso: accanto al file c'è la sua impronta SHA-256, da confrontare con `Get-FileHash hasty.exe`.

Per compilarlo da te serve [Rust](https://rustup.rs) con i Visual Studio Build Tools (C++).

```powershell
cargo build --release
.\target\release\hasty.exe
```

Non si installa: i dati stanno in `%LOCALAPPDATA%\Hasty`, ed eliminando quella cartella e l'EXE non resta altro. Fa eccezione la registrazione fra i browser di Windows, se l'hai chiesta: toglila prima dalle Impostazioni.

| Opzione | Effetto |
|---|---|
| `hasty.exe haste.it` | apre l'indirizzo, in una scheda della finestra già aperta se c'è |
| `--private` | finestra privata |
| `--profile=Lavoro` | un altro profilo, con cookie e preferiti suoi |
| `--data=D:\cartella` | un'altra cartella per i dati |

## Cosa fa

- Schede: riordino, clic centrale per chiudere, menu con il tasto destro, elenco (`Ctrl+Maiusc+A`), riapertura, sessione ripresa all'avvio. Un link aperto con `Ctrl` o con la rotella resta dietro.
- Barra unica per indirizzi e ricerche, con suggerimenti da preferiti, pagine viste, ricerche già fatte e motore di ricerca; il nome di un sito già visto si completa da solo mentre lo scrivi (`Canc` lo toglie). Il tasto destro ha anche “Incolla e vai”.
- Al primo avvio, una pagina breve porta qui con un clic i preferiti di Chrome o Edge: legge solo i loro file dei preferiti e non li modifica.
- Preferiti (importa ed esporta il file HTML di qualsiasi browser), cronologia giorno per giorno, download, stampa, strumenti di sviluppo. Quello che togli da un elenco si può rimettere subito.
- L'ingrandimento (`Ctrl` con `+`, `-` e `0`) viene ricordato per ogni sito.
- Se chiudi durante un download, o una pagina con modifiche non salvate, lo dice prima.
- Può essere il browser predefinito: il pulsante nelle Impostazioni lo mette fra i browser di Windows (solo per il tuo utente) e apre la pagina dove scegli tu. Un altro lo toglie.
- Fotocamera, microfono, posizione e notifiche: ogni sito deve chiedere. Le risposte si rivedono e si cambiano dalle Impostazioni.
- `F1` apre l'aiuto: le risposte alle domande più comuni e tutte le scorciatoie.
- Per i suggerimenti le parole scritte nella barra vanno al motore di ricerca scelto, senza cookie. Un indirizzo completo non viene inviato, una finestra privata non invia niente, e si spegne dalle Impostazioni.
- Finestre private: niente cronologia, cookie o dati su disco.
- Blocco di annunci, tracciatori e finestre pubblicitarie, anche nelle finestre private, con le liste di EasyList e uBlock Origin aggiornate ogni giorno. Toglie anche i riquadri vuoti. Lo scudo nella barra (`Ctrl+Maiusc+B`) dice quante richieste ha fermato e lo spegne su un sito o ovunque.
- Schede ferme sospese dopo 5 minuti e poi scaricate. Mai se suonano o usano microfono, fotocamera, schermo, una chiamata o un video in finestra; mai scaricate se ci hai scritto. Una scheda scaricata torna allo stesso punto della pagina, con Indietro e Avanti.
- Le password: le salva, le scrive da solo nei siti, le cerchi e le modifichi nella pagina Password. Si importano con un clic da Firefox e, dove il browser lo permette, da Chrome, Edge, Brave e Opera; altrimenti da un file CSV.
- La memoria usata è sempre nella barra; un clic mostra quanto pesa la finestra e quanto il motore.

Le scorciatoie sono quelle di Chrome ed Edge. `Maiusc+Esc` apre la pagina Memoria.

Si usa tutto anche senza mouse: `F6` passa dalla pagina alle schede, alla barra e di nuovo alla pagina (`Maiusc+F6` al contrario), le frecce si muovono lì dentro, `Invio` o `Spazio` premono, `Esc` torna alla pagina, `F10` apre il menu. L'indirizzo è `Ctrl+L`. Schede e pulsanti hanno un nome per i lettori di schermo; la finestra segue i temi a contrasto e la dimensione del testo scelti in Windows.

## Quanta memoria usa

Misurata il 26 dicembre 2026 su un PC con Windows 11 e 8 GB: memoria privata di tutti i processi, profili nuovi, le stesse quattro pagine (`tests\memory.ps1`). Una seconda misura, con una compilazione in corso, si scosta di meno del 6%.

| | Hasty | Chrome |
|---|---|---|
| Finestra vuota | 143 MB | 358 MB |
| 4 pagine aperte | 390 MB | 406 MB |
| Riaperto con le stesse 4 schede | 202 MB | non misurato |

Con le pagine aperte pesa quanto Chrome, perché il motore è lo stesso: il guadagno sta nelle schede non ancora caricate e in quelle scaricate. Sospenderne tre su quattro le ferma, ma da solo ha liberato appena 4 MB. L'EXE pesa 900 KB.

La finestra vuota è stata rimisurata il 27 dicembre: pesava 3 MB, ma la prima pagina doveva aspettare l'avvio del motore. Ora il motore si prepara mentre scrivi: da Invio alla prima immagine, con una pagina su questo PC, passano circa 0,14 secondi invece di 0,47.

## Limiti

- **Il motore è Chromium** (WebView2, aggiornato da Microsoft). La finestra pesa pochi megabyte, le pagine quanto altrove: il risparmio viene dalle schede scaricate o non ancora caricate.
- **Niente estensioni.** Il motore può caricarle, ma senza pulsanti né finestre, e le ignora nelle finestre private.
- **Nessun blocco ferma tutto.** Al primo avvio, finché le liste non arrivano, valgono solo le cento reti più grandi. Le regole che riscrivono il codice o le intestazioni delle pagine, o ripuliscono gli indirizzi, non sono applicate. Gli annunci dentro i video cambiano spesso e possono tornare.
- **Una scheda scaricata viene riaperta dal sito**: tornano indirizzo, punto della pagina, Indietro e Avanti, non i riquadri che scorrono dentro la pagina né i dati che il sito tiene solo finché la scheda è aperta. Riaprendo Hasty restano solo gli indirizzi.
- **Un sito a cui permetti le notifiche** non viene mai sospeso, quindi continua a occupare memoria. Gli altri, da sospesi, si fermano: anche un caricamento di file in corso.
- **L'avviso di modifiche non salvate** non si vede se lo chiede solo un riquadro di un altro sito dentro la pagina.
- **Il testo scritto** in componenti che il sito tiene chiusi (rari) non si vede: quella scheda potrebbe essere scaricata lo stesso.
- **La sessione salvata** è quella della prima finestra; quelle aperte con Ctrl+N non vengono riprese.
- **Le password di Chrome, Edge e Brave** spesso sono chiuse in modo che solo quel browser possa aprirle. Hasty non aggira questa protezione: ti guida a esportarle in un CSV e poi ti propone di eliminare il file. Lo stesso vale per un Firefox con la password principale.
- **Chi usa il tuo account di Windows già aperto** può leggere le password salvate: Hasty non chiede il PIN prima di mostrarle. Il file `password.dat` non si apre su un altro PC o con un altro account.
- **I login dentro componenti chiusi** (shadow DOM), come quello di Reddit, non vengono riconosciuti. Non ci sono passkey né un generatore di password.
- **I lettori di schermo** trovano nomi, stati e comandi di schede e pulsanti e il nome del campo dell'indirizzo (provato con UI Automation); nessuno ha ancora usato la finestra ascoltandola.
- Solo in italiano, solo Windows x64. L'EXE non è firmato.

## Prove

```powershell
cargo test
node tests\e2e.mjs target\release\hasty.exe     # il browser vero, senza usare mouse e tastiera
node tests\use.mjs target\release\hasty.exe     # l'uso di ogni giorno e i casi limite: due o tre minuti
node tests\faults.mjs target\release\hasty.exe  # il motore che cade o si ferma: un minuto
node tests\shield.mjs target\release\hasty.exe web   # il blocco della pubblicità: serve la rete
node tests\sites.mjs target\release\hasty.exe   # una dozzina di siti veri: serve la rete
powershell -File tests\a11y.ps1 -Exe target\release\hasty.exe   # nomi, tastiera e lettore di schermo
powershell -File tests\memory.ps1 -Kind hasty -Exe target\release\hasty.exe
```

Com'è fatto e perché: [docs/architecture.md](docs/architecture.md). Aspetto: [DESIGN.md](DESIGN.md).

## Licenza

[MIT](LICENSE): puoi usare, modificare e distribuire Hasty liberamente, conservando la nota di copyright.

Il confronto con le liste è di [adblock-rust](https://github.com/brave/adblock-rust) di Brave (MPL 2.0), usato senza modifiche. Le liste non sono dentro Hasty: le scarica da [EasyList](https://easylist.to/) e [uBlock Origin](https://github.com/uBlockOrigin/uAssets), con le loro licenze.
