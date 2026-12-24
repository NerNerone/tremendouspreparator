# Formati dei file

Gli schemi JSON (draft 2020-12) di questi formati sono in [`schema/`](schema/): `syllabus`, `questions`,
`flashcards`, `books`, `tools` (contenuti) e `plan`, `assessment`, `feedback_status` (file che scrive
un'AI in `progress/`). Il controllo completo (anche di qualità) si fa con `prep check <cartella>` o con
«Controlla» nella pagina Contenuti dell'app.

## Esame — `content/syllabus.json`

Ogni pacchetto contenuti descrive **un esame**. L'app tiene un archivio separato per esame
(contenuti e progressi in `exams/<id>/` nella cartella dati) e lo sceglie dal selettore in Home.

```json
{ "schema": 1, "id": "fisica-1", "title": "Fisica I — esame scritto",
  "exam": { "questions": 30, "mcq": 20, "fill": 10, "options": 5, "minutes": 60,
            "correct": 1.0, "wrong": -0.25, "omitted": 0.0, "pass": 18.0,
            "dates": [ { "label": "1° appello", "date": "2027-02-10" } ] },
  "subjects": [ … ] }
```

- `id`: identificativo **stabile** dell'esame (minuscole, cifre, trattini). Importando un pacchetto
  con un `id` già installato se ne aggiornano i contenuti; con un `id` nuovo si aggiunge un esame.
  Se manca viene ricavato dal titolo, quindi cambiare il titolo creerebbe un esame diverso:
  meglio indicarlo sempre.
- `title`: nome mostrato nel selettore.
- `cfu` (facoltativo) in ogni unità: crediti dell'unità. Pesano le unità nella stima della
  preparazione e, di base, nelle simulazioni (più domande dove ci sono più CFU). Se manca (o è 0 in
  tutte le unità di una materia) il peso non è indicato: le unità pesano uguale nella stima e nelle
  simulazioni l'app estrae a ogni prova un peso da 1 a 3 per unità. Chi studia può comunque
  scegliere il peso a mano (Simulazioni › Peso delle unità), solo per le proprie simulazioni.
- `exam_weight` (facoltativo) in ogni unità: peso dell'unità nelle simulazioni per tipo di domanda,
  `{ "mcq": 3, "fill": 6 }`; ogni chiave è facoltativa e dove manca vale `cfu`. Serve quando
  all'esame un'unità ha, per esempio, più completamenti che crocette. Non tocca la stima della
  preparazione, che resta sui `cfu`.
- `exam` (facoltativo): regole della simulazione d'esame, per materia. Senza (o con `questions` 0)
  l'app propone simulazioni da 20 domande in 30 minuti, senza soglia di superamento. Chi studia può
  comunque scegliere a mano domande per tipo e minuti (Simulazioni › Domande e tempo), solo per le
  proprie simulazioni; `pass` vale in proporzione se le domande sono di più o di meno.
- `exam.source_priority` (facoltativo): fonti da preferire al **primo giro** su un argomento, con
  un peso `w` da 0 a 1 (più alto = prima):
  `"source_priority": [ { "tag": "e26a1", "w": 1.0 }, { "tag": "adhoc", "w": 0.9 }, { "tag": "tb", "w": 0.8 }, { "tag": "ed", "w": 0.4 } ]`.
  `tag` si confronta con l'inizio della parte dell'id dopo la materia (`ed` vale per `bio-ed01-…`,
  `bio-ed13-…`); se nessuna voce corrisponde all'id, con il gruppo della domanda (`group`, o quello
  ricavato da `source`), che deve contenere il tag senza badare a maiuscole, spazi e punteggiatura
  (solo tag di almeno 3 caratteri: `adhoc` → «Banca ad hoc»). Vale la prima voce che corrisponde; le
  fonti non elencate pesano 0,5. Negli allenamenti e nel ripasso distanziato, sugli argomenti sotto il 30% di padronanza le
  domande mai viste escono in ordine di peso (la padronanza qui è la stima automatica, senza la
  revisione dell'AI) (pesi che distano meno di 0,3 si mescolano); sopra il
  30%, o senza `source_priority`, in ordine casuale. Un tag che non corrisponde a nessuna domanda è
  un avviso di `prep check`.
- `sections` (facoltativo): schede informative dell'esame mostrate in Tu › App, ciascuna con
  `title`, `summary` (una riga, sempre visibile) e `body` (testo completo, dietro il pulsante «i»):
  `"sections": [ { "title": "Regole d'esame", "summary": "Tre prove lo stesso giorno", "body": "…" } ]`.
- in ogni materia, facoltativi: `short`, nome breve per i selettori (es. "Chimica"); `icon`, nome di un simbolo incluso nell'app (`biotech`, `science`, `bolt`, … elenco in `crates/prep-core/src/subject_icons.rs` e nella guida 2.2); `icon_svg`, tracciato SVG 24×24 a una tinta (solo comandi di tracciato, ≤ 2048 caratteri, ha la precedenza su `icon`); `color`, `#RRGGBB`. Senza icona l'app usa le iniziali del nome breve, senza colore l'ordine delle materie; i pacchetti precedenti restano validi.
- strumenti della materia, facoltativi: `tools`, id degli strumenti della materia: quelli del pacchetto
  (`content/tools/<id>.json`, vedi sotto) e quelli inclusi nell'app (`"tavola-periodica"`); uno strumento
  del pacchetto che nessuna materia elenca vale per tutte; un id inesistente si ignora e `prep check` lo segnala; e
  `links`, testi del pacchetto da aprire al volo, con `label` e gli stessi campi di `ref` (vedi sotto):
  `"links": [ { "label": "Nomenclatura", "book": "chi-manuale", "file": "books/chimica/manuale/02-nomenclatura.md", "section": "2.1" } ]`.
  In Studia stanno nel foglio «Strumenti» (con «Crea con l'AI»), separati da Quiz, Flashcard e
  Simulazione; le prove ufficiali si scelgono dentro Simulazione e non vanno tra i `links`.
  I colori delle materie seguono il loro ordine nel file.
- `official` (facoltativo): prove ufficiali da rifare così com'erano, con le domande che hanno id
  `<materia>-<tag>-…` (in ordine): `"official": [ { "tag": "a1", "label": "1° appello 2025" } ]`.
  Si scelgono dentro Simulazione (Studia); compaiono solo quelle che hanno domande nella materia scelta.

## Domande — `content/questions/<qualsiasi>.json`

```json
{ "schema": 1, "questions": [
  { "id": "fis-u2-q001", "topic": "fis-u2-t1", "type": "mcq", "difficulty": 2, "source": "libro:fisica.md#cinematica",
    "text": "…", "options": ["…","…","…","…","…"], "answer": 2, "explanation": "…" },
  { "id": "fis-u2-q004", "topic": "fis-u2-t1", "type": "fill",
    "text": "… ____ …", "numeric": { "value": 19.6, "tolerance": 0.02, "unit": "m/s" }, "explanation": "…" },
  { "id": "fis-u3-q004", "topic": "fis-u3-t2", "type": "fill",
    "text": "… ____ …", "answers": ["Archimede"], "explanation": "…" }
]}
```

- `group` (facoltativo): nome della fonte nel filtro «Fonti» (quiz personalizzato e pagina dell'unità, valido anche
  per i quiz di argomento), es. "Eserciziario Rossi", "Slide del prof. Rossi"; se manca viene ricavato da `source`.
- `id` univoco e **stabile** (le sessioni lo referenziano): `<materia>-u<n>-q<NNN>`; i generati da un libro possono
  usare un suffisso, es. `fis-u3-b012`.
- `topic`: id di un argomento di `content/syllabus.json`.
- `mcq`: 5 opzioni, `answer` = indice 0-based. Opzioni di lunghezza simile: `prep check` avvisa se in una
  fonte la giusta è troppo spesso la più lunga o la più corta (oltre il 35%, da 10 domande in su).
- `fill` testuale: `answers` = varianti accettate (confronto senza maiuscole, accenti e punteggiatura ai bordi).
- `ref` (facoltativo) = rimando "Se vuoi approfondire":
  `{"book": "fis-giancoli", "file": "books/fisica/giancoli/09-fluidi.md", "section": "9.3", "page": 245}`.
  `section` può essere il titolo completo o il suo inizio (es. "9.3"); se manca, conta `page`. Senza `ref` l'app usa il
  primo capitolo di `content/books.json` che elenca l'argomento della domanda.
- `fill` numerico: `numeric.value` + `tolerance` relativa (0,02 = ±2%). L'utente può scrivere `1,5`, `3e-4`,
  `3x10^-4`, `3·10⁻⁴`, anche seguiti dall'unità.
- `figure` (facoltativo): figura mostrata sotto il testo, un **SVG del pacchetto**: `content/figure/<nome>.svg`
  oppure una figura di un libro (`books/…/*.svg`). Niente formati raster e niente `<image>` verso file esterni
  (l'app non le carica). `figure_alt` (facoltativo) è la didascalia.
  Es. `"figure": "content/figure/moto-uniforme.svg", "figure_alt": "Grafico spazio-tempo"`.

## Flashcard — `content/flashcards/<qualsiasi>.json`

```json
{ "schema": 1, "cards": [ { "id": "bio-u3-c001", "topic": "bio-u3-t3", "front": "…", "back": "…", "source": "…" } ] }
```

- Facoltativi, come per le domande: `ref`; `figure` (sul fronte), `back_figure` (sul retro, dopo averla girata;
  senza, il retro ripete quella del fronte) e `figure_alt` (didascalia), con gli stessi percorsi ammessi.

## Strumenti — `content/tools/<id>.json`

Pagine da consultare (Studia › Strumenti), descritte solo con dati: l'app ne disegna tre tipi e
scarta il resto. Campi comuni: `schema` 1, `id` (minuscole, cifre, trattini; dà il nome al file),
`title`, `subtitle` e `info` facoltativi, `kind`.

- `"grid"`: `columns`, `rows` (1–40), `categories` (`name`, `color` `#RRGGBB` facoltativo),
  `column_labels`/`row_labels` facoltativi, `cells` con `x`, `y` (da 1), `label` (1–4 caratteri),
  `top`, `bottom`, `category`, e la scheda: `title`, `subtitle`, `details` (`label`/`value`; senza
  `value` è un titoletto), `text`.
- `"list"`: `sections` con `title` e `items` (`title`, `value`, `body`); si cercano nell'app.
- `"calc"`: `inputs` (`id`, `label`, `unit`, `default`) e `outputs` (`id` facoltativo, `label`,
  `unit`, `formula`, `digits`). Formule: numeri col punto, `+ - * / ^`, parentesi, gli id dei campi
  e dei risultati precedenti, `pi`, `e`, `sqrt ln log log2 exp sin cos tan asin acos atan abs round
  min max pow`; nient'altro.

Esempi in `examples/esempio/content/tools/` (tutti e tre i tipi), schema in
`docs/schema/tools.schema.json`, guida al capitolo 9. In Gestisci contenuti si copiano tra i
pacchetti e si condividono uno alla volta.

## Sessioni — `progress/sessions/AAAA-MM/<id>.json` (scritte dall'app)

```json
{ "schema": 1, "id": "20261110T182205Z-fis-exam-1a2b", "kind": "exam",
  "subject": "fis", "unit": null, "started_at": "…", "ended_at": "…", "app_version": "0.1.7+7-abc1234",
  "device": "android",
  "items": [ { "id": "fis-u2-q001", "topic": "fis-u2-t1", "kind": "q", "given": "C", "correct": true, "unsure": true, "secs": 41 } ],
  "score": { "correct": 20, "wrong": 6, "omitted": 5, "unsure": 4, "points": 19.4, "max": 31.0, "passed": true },
  "weights": { "fis": { "mode": "caso", "units": { "fis-u1": 2, "fis-u2": 3, "fis-u3": 1 } } } }
```

`weights` (solo simulazioni, facoltativo): per materia, il peso delle unità usato nella prova; `mode`
`pacchetto` (`cfu` o `exam_weight`), `caso` (estratti per questa prova) o `mano` (scelti da chi
studia). `units` vale per le crocette e, se `fill` manca, anche per i completamenti; `fill`
(facoltativo) è il peso delle unità per i completamenti quando è diverso. Lo stesso formato si usa
nelle impostazioni (`sim_weights`).

`minutes` (solo simulazioni, facoltativo): minuti dati per tutta la prova, somma delle materie; 0 =
senza limite. Assente nelle sessioni di prima. Domande e minuti possono essere diversi da quelli di
`exam`: la soglia è `pass` in proporzione alle domande della materia nella prova (`passed` assente se
il pacchetto non ha una soglia).

`scores` (solo simulazioni con più materie, facoltativo): punteggio di ogni materia, stesso formato di
`score`, con `passed` sulla soglia d'esame applicata alla materia. Le materie non si sommano: `score`
resta il conteggio di tutte le risposte e il suo `passed` è vero solo se passano tutte. Nelle
sessioni scritte prima di questo campo `score.passed` era sul totale: va ricalcolato per materia
dagli item (materia dall'argomento), come fanno l'app e `prep report`.

`kind`: `practice` · `exam` · `review` · `flashcards` (item con `grade` 0–3) · `flags` (item con `flag` true/false) · `drill` · `terms`.
`drill`: «Rifai le N sbagliate ora», la ripetizione subito dopo un allenamento, un ripasso o
un'altra ripetizione delle sole domande sbagliate o «Non lo so», con le opzioni rimescolate. Le
risposte sono appena viste: la sessione conta solo come tempo di studio, non per padronanza,
ripasso, insicure, errori, tipi di errore né refusi (e non nei numeri del profilo in Squadra). Le
versioni dell'app di prima non la leggono e la saltano.
`terms`: ripasso del mazzo «Termini da fissare» (vedi sotto); item con `kind` `"term"`, `id` della
domanda e `grade` 0 «Non lo so» · 1 «Quasi» · 2 «Lo so». Come `drill` conta solo come tempo di
studio (e come carte nei numeri del profilo), non per padronanza, ripasso o errori. Le versioni
dell'app di prima non la leggono e la saltano.
`term: true` su un item (allenamento e ripasso, facoltativo): «Aggiungi ai termini» dopo la
correzione di un completamento a parole, anche giusto. La risposta resta quella che è.

Il mazzo **Termini da fissare** non è un file: l'app lo calcola dalle sessioni. Ci entrano i
completamenti a parole (non quelli con `numeric`) sbagliati, saltati, «Non lo so» o `why` `lacuna`
negli ultimi 7 giorni, più quelli con `term: true` (senza limite di giorni). Davanti la frase con lo
spazio, dietro la prima risposta accettata e la prima frase di `explanation`. Una carta esce dopo 2
«Lo so» dati dopo l'ultimo errore (o l'ultima aggiunta a mano); un errore nuovo la rimette dentro.
`contested: true` su un item: completamento giusto grazie a una contestazione (vedi sotto).
`dontknow: true` su un item (allenamento e ripasso, facoltativo): «Non lo so», nessuna risposta
data (`given` null, `correct` false). Conta come errore per il ripasso ma a parte: è una lacuna,
non una distrazione, e non è mai una risposta «di fretta». Nelle sessioni scritte prima di questo
campo un completamento sbagliato di 1–2 caratteri vale come «Non lo so».
`typo: true` su un item (allenamento e ripasso, facoltativo): completamento giusto solo dopo
l'avviso di refuso. Un completamento non numerico a una lettera da una risposta accettata (una
lettera in più, in meno, cambiata o due scambiate, in una sola parola di almeno 5 lettere e con la
stessa iniziale; niente cifre né simboli chimici) non viene corretto: l'app chiede di riscriverlo.
Se quello che è scritto è la risposta di un altro completamento del pacchetto («alchini» per
«alcheni») l'avviso non c'è: è un concetto sbagliato, non un refuso. Riscritto giusto conta come giusto
(`correct` true, `given` la risposta riscritta), con il segno di refuso; riscritto in altro modo è
sbagliato come sempre. Nelle simulazioni l'avviso non c'è. `prep report` li conta in fondo a «Tipi
di errore».
`secs`: secondi fino alla risposta. `read_secs` (facoltativo): secondi passati sulla domanda dopo la
conferma, a leggere la correzione (al massimo 300; 0 o assente nelle simulazioni con correzione alla
consegna). Nelle sessioni scritte prima di `read_secs` la lettura è compresa in `secs`. Il tempo di
studio di un giorno è `secs + read_secs` di domande (ripetizioni comprese) e flashcard, al massimo 10 minuti l'una, più il
tempo nel lettore dei libri: quest'ultimo resta sul dispositivo (`letture.json` nella cartella
dell'esame, fuori da `progress/`) e non si sincronizza.
`skip_read: true` su un item (allenamento, ripasso e ripetizione, facoltativo): dopo un errore si è
premuto «Avanti» prima della fine del conto alla rovescia (3–5 secondi, secondo la lunghezza della
spiegazione) e non si è tornati a leggere la spiegazione almeno per quel tempo. La risposta conta come
sempre. `prep report` ne scrive il totale in fondo a «Tipi di errore».
`why` (allenamento e ripasso, facoltativo, solo su risposte sbagliate): tipo di errore scelto da chi
studia dopo la correzione, `distrazione` · `lacuna` (non lo sapeva) · `calcolo` · `tranello`.
Una `lacuna`, come «Non lo so», mette la domanda in testa al ripasso; gli altri tipi contano come
un errore normale. Assente nelle sessioni di prima e quando non è stato scelto.
`note` (flashcard, facoltativo): la spiegazione scritta a parole prima di girare la carta. Nella
revisione serve a vedere come chi studia la spiega, non solo il voto che si è dato.

## Feedback — `progress/feedback/AAAA-MM/<id>.json` (scritti dall'app) e `progress/feedback_status.json`

```json
{ "schema": 1, "id": "20261206T140450Z-fb-b751", "created_at": "…", "kind": "question",
  "category": "domanda", "session": "…", "context": "…", "item": "bio-ed04-f018", "text": "…",
  "app_version": "0.1.9+12-abc1234" }
```

`kind`: `session` (fine quiz, con `rating` 1–5) · `general` · `question` (domanda segnalata) ·
`contest` (completamento contestato, con `given` = risposta data). Una contestazione vale subito:
la risposta `given` è accettata per la domanda `item` e le sessioni che la contengono la contano
giusta (punteggio ricalcolato alla lettura, i file restano immutabili). Le risposte stanno in
`feedback_status.json`:

```json
{ "schema": 1, "items": { "20261206T140450Z-fb-b751": { "status": "integrato", "reply": "…" } } }
```

`status`: `letto` · `in lavorazione` · `integrato` · `non applicabile`. Una contestazione con
`non applicabile` (o `respinto`) è respinta: la risposta torna sbagliata ovunque. Se è giusta,
aggiungila ad `answers` della domanda e rispondi `integrato`.
`prep -- validate .` controlla `feedback_status.json`: che si legga, che ogni risposta sia a un
feedback che esiste e che lo stato sia uno di quelli sopra (un file illeggibile l'app lo ignora
tutto, e le contestazioni respinte tornerebbero accettate).

## Obiettivi del giorno — `progress/goals/AAAA-MM-GG/<id>.json` (scritti dall'app)

Ogni volta che si confermano o si cambiano gli obiettivi l'app crea un file nuovo (mai sovrascritto);
vale quello con `updated_at` più recente. `topics` e `targets` sono paralleli: domande da fare oggi
per argomento. Una versione con `topics` vuoto vuol dire «obiettivi tolti».

```json
{ "date": "2026-11-25", "topics": ["bio-u2-t3", "fis-u1-t2"], "targets": [38, 38],
  "confirmed_at": "2026-11-25T07:40:00Z", "updated_at": "2026-11-25T07:40:00Z" }
```

`from_plan` (facoltativo): obiettivi presi dal piano, con l'`updated_at` della versione del piano.
Se arriva un piano più recente l'app li rifà da quello (una versione nuova). Senza `from_plan` sono
scelti o cambiati a mano: l'app non li tocca da sola e, se sono diversi dal piano di oggi, mostra
«Gli obiettivi di oggi sono diversi dal piano» con «Riallinea al piano». Per cambiare gli obiettivi
di oggi da fuori basta quindi scrivere un piano nuovo, senza toccare `progress/goals/`.

Nella revisione servono a capire cosa si era deciso di studiare e quanto è stato fatto (le sessioni
dello stesso giorno sugli stessi argomenti).

## Piano giorno per giorno — `progress/plan/<stamp>-<chi>.json` (app o AI)

Il piano fino all'appello (Obiettivi · Settimana e Mese). Ogni modifica è un file **nuovo**
(`AAAAMMGGThhmmssZ-app.json` dall'app, `…-ai.json` dall'AI): vale quello con `updated_at` più
recente (quelli con la data oltre 10 minuti nel futuro non contano). Il piano di oggi diventa gli
obiettivi di oggi.

```json
{ "schema": 1, "updated_at": "2026-12-02T08:00:00Z", "by": "Claude (chat)",
  "title": "Prima Chimica, poi le simulazioni",
  "why": "Una-tre frasi: perché questo ordine e questo carico.",
  "week_minutes": [0, 0, 0, 0, 40, 0, 0],
  "plan_minutes": [135, 135, 135, 135, 40, 135, 135],
  "sim_days": 3, "auto": true, "rolled_until": "2026-12-01",
  "days": {
    "2026-12-02": { "topics": [ { "topic": "chi-u2-t3", "questions": 30, "why": "padronanza 22% · 3 CFU" } ],
                    "review": 15 },
    "2026-12-07": { "sim": true },
    "2026-12-06": { "rest": true, "note": "riposo" } },
  "milestones": [ { "kind": "subject", "subject": "chi", "target": 0.65, "by": "2026-12-10",
                    "text": "Chimica oltre il 65%" } ] }
```

- `week_minutes`: minuti scelti dall'utente per lunedì..domenica (0 = automatico, 5 = riposo);
  `plan_minutes`: quelli su cui è calcolato il piano.
- `days`: per giorno (AAAA-MM-GG) gli argomenti (id del syllabus) con le domande previste e il
  perché, le domande di `review` (ripasso), `sim` (simulazione), `rest`, `note`.
- `auto`: i giorni saltati si ridistribuiscono sui giorni dopo (`rolled_until` = fin dove). Con
  almeno 2 giorni di studio saltati (argomenti in programma e nessuna domanda) l'app chiede prima:
  «Ricalibra» rifà i giorni da oggi con gli stessi minuti, tenendo giorni passati, simulazioni e
  riposi, e scrive una versione con `by` = `app (ripartenza)`; «Sposta e basta» sposta come sempre.
- `milestones`: `kind` `subject` (padronanza di una materia, `target` 0..1), `coverage` (ogni
  argomento visto `target` volte), `sims` (simulazioni complete).
- `prep -- plan .` mostra il piano in vigore; `prep -- plan . --propose` stampa la proposta
  dell'app in JSON, da cui partire.
- `prep -- validate .` controlla che ogni versione si legga, con giorni AAAA-MM-GG e argomenti del
  syllabus (l'app scarterebbe in silenzio il resto).

## Valutazione esterna — `progress/assessment.json` (facoltativa)

```json
{ "schema": 1, "generated_at": "2026-11-12T20:00:00Z", "generated_by": "revisione",
  "summary": "Due-tre frasi sullo stato complessivo.",
  "subjects": { "fis": { "note": "…" } },
  "units": { "fis-u3": { "note": "…" } },
  "topics": { "fis-u3-t4": { "mastery": 0.35, "note": "confondi r² e r⁴ in Poiseuille" } },
  "priorities": [ { "topic": "fis-u3-t4", "reason": "…" } ],
  "plan": [ "Oggi: …", "Domani: …" ] }
```

`mastery` (0..1) fa da ancora per l'argomento: vale come 4 risposte, poi contano quelle nuove:
`(4 · mastery + somma dei punteggi delle risposte dopo generated_at) / (4 + numero di risposte)`. `prep -- validate .` controlla che il file si legga, che materie, unità e
argomenti esistano nel syllabus, che `mastery` sia tra 0 e 1 e che `generated_at` non sia nel futuro
(l'ancora non varrebbe per nessuna sessione).

Come si leggono percentuali e andamento, e come si scrive una revisione: guida, capitolo 10.

## Esiti degli appelli — `progress/esiti/<AAAA-MM-GG>-<nome>.json` (facoltativi, scritti dall'AI)

Il compito vero, risposta per risposta. L'app non li legge: servono a chi rivede i progressi, perché
un esame vero pesa più di ogni stima. Accanto può stare un resoconto `.md` con lo stesso nome.

```json
{ "schema": 1, "date": "2027-06-15", "label": "Appello di prova", "note": "da dove vengono i dati",
  "prove": [
    { "subject": "mat", "version": "codice del compito",
      "official_score": { "total": 24.0, "rounded": 24, "mcq": 14.0, "open": 10.0, "passed": true },
      "counts": { "mcq_ok": 14, "mcq_err": 0, "mcq_omit": 1, "open_ok": 10, "open_err": 0, "open_omit": 6 },
      "items": [ { "n": 1, "id": "mat-pr1-01", "topic": "mat-u1-t1", "type": "mcq",
                   "given": "A", "key": "A", "result": "ok", "note": "facoltativa" } ] } ] }
```

- `id` è quello della domanda nel pacchetto, se la prova è stata aggiunta; `topic` serve sempre.
- `result`: `ok` · `err` · `omit`. `type`: `mcq` · `fill`, come nelle domande.
- Senza esito ufficiale si toglie `official_score` e si scrive in `note` che è una stima.

## Che cosa resta sul dispositivo

Non arriva mai nel repository: chi rivede i progressi non può vederlo e deve chiederlo.

| file | contenuto |
|---|---|
| `agenda.json` | il calendario di tutti gli esami: per ognuno nome, `cfu`, `pack` (pacchetto collegato), `calls` (appelli: `date`, `time`, `label`, `kind`, `enroll` = ultimo giorno per iscriversi), `target` (appello a cui si punta), `passed` e `grade`; per gli esami senza pacchetto `topics` da spuntare e `tasks` (`day`, `name`, `minutes`, `done`). `free` = minuti liberi da lunedì a domenica, una cifra per tutti gli esami; `accepted` = giorni troppo pieni lasciati così |
| `settings.json` | preferenze; in `nudge` quanto si vuole essere spinti, i giorni di riposo (`rest`, 0 = lunedì) e l'ora del richiamo |
| `letture.json` | tempo nel lettore dei libri |
| `groups.json`, `studyday.json`, `strade/` | squadra, punti, study day: un gioco sul tempo di studio, non dicono nulla della preparazione |

L'agenda passa solo fra i dispositivi della stessa persona. Ogni voce ha `at`, l'istante dell'ultima
modifica: vince la più recente; `gone` = tolta.

## Catalogo libri — `content/books.json`

```json
{ "schema": 1, "books": [
  { "id": "fis-giancoli", "subject": "fis", "title": "Fisica — Giancoli", "author": "…",
    "chapters": [ { "file": "books/fisica/giancoli/09-fluidi.md", "title": "9 Meccanica dei fluidi",
                    "topics": ["fis-u3-t1", "fis-u3-t2", "fis-u3-t3"] } ] } ] }
```

I capitoli sono file markdown in `books/`. Segnaposto di pagina del libro originale: `<!-- p. 245 -->` (li genera
`tools/pdf2md.py`). Il lettore divide i capitoli in sezioni ai titoli `#`, `##`, `###`.

### Formule a blocco — `books/_math/<sha1>.svg` (generati da `tools/mathsvg.mjs`)

Ogni formula su righe proprie (`$$…$$`) di libri e formulari diventa un SVG di MathJax; il nome è
lo sha1 del testo TeX tra i `$$` (senza spazi ai bordi). Senza il file l'app mostra la formula
convertita in testo. Lo script rifà solo quello che manca: `node tools/mathsvg.mjs <radice>`.

- Nell'app la formula sta su una riga: se è più larga dello schermo si scorre di lato, e un tocco
  la apre intera a tutto schermo, con lo zoom.
- Per formule comode sul telefono: catene lunghe di `\text{…}` con frecce (vie, passaggi) stanno
  meglio come elenco puntato; formule indipendenti vanno in blocchi `$$` separati.


## Formulario per unità — `content/formulari/<id unità>.md` (facoltativo)

Un file Markdown per unità con le formule, le costanti e i termini da tenere sott'occhio durante
i quiz (guida 5.3, prompt 8.10):

```markdown
# Formulario · Cinematica

Testo che vale per tutta l'unità (costanti, convenzioni).

## Moto rettilineo uniforme

$$s = s_0 + v\,t$$

## fis-u2-t2 Caduta libera

- **Accelerazione di gravità**: $g = 9{,}81$ m/s².
```

- Nome del file: l'`id` dell'unità di `syllabus.json` (minuscole, cifre, trattini), niente
  sottocartelle. Aggiunto da Gestisci contenuti, il file si chiama `formulario-<id unità>.md`.
- Un titolo `##` per argomento: il nome dell'argomento (senza badare a maiuscole, accenti e
  punteggiatura ai bordi) o un testo che comincia con il suo id. Prima del primo `##`, quello che
  vale per l'unità; dentro un argomento `###` per le parti.
- Stesso Markdown dei capitoli dei libri (formule `$…$` e `$$…$$`, tabelle, riquadri, figure);
  le formule a blocco diventano SVG in `books/_math/` con `tools/mathsvg.mjs` (vedi «Formule a blocco» sopra).
- Nell'app: dal foglio dell'argomento, dalla pagina dell'unità e nei quiz di allenamento e
  ripasso (non nelle simulazioni), aperto sulla sezione dell'argomento; in evidenza sugli
  argomenti sotto il 30% di padronanza. Senza file, una pagina con le flashcard dell'argomento.
- `prep validate` segnala i file di unità che non esistono, i titoli `##` che non sono argomenti
  dell'unità e i formulari vuoti. Non c'è uno schema JSON: è testo Markdown.
- Viaggia nei pacchetti e con la sincronizzazione come i capitoli; le versioni dell'app prima del
  15 dicembre 2026 rifiutano un pacchetto che lo contiene.

## Backup dell'app — `tremendous-preparator-backup-AAAAMMGG.json.gz` (scritto dall'app)

Creato da Impostazioni › App › Backup e ripristino, con le parti scelte; si ripristina dallo stesso
punto o aprendo il file con l'app. JSON compresso con gzip:

```json
{ "format": "tremendous-preparator-backup", "version": 1, "created": "2026-12-08T10:00:00Z",
  "app_version": "…",
  "exams": [ { "id": "semestre-aperto", "name": "…",
               "contents": { "content/syllabus.json": "…", "books/…": "…" },
               "progress": { "progress/sessions/2026-12/….json": "…" } } ],
  "settings": { "username": "…", "theme_mode": 0, "…": "…" },
  "identity": { "user_id": "…", "p2p_room_key": "…", "owner": "…", "repo": "…" },
  "groups": { "active": "…", "groups": [ … ] },
  "history": { "days": { "2026-12-01": 3600 }, "pts": { … }, "pits": { … }, "what": { … } } }
```

- `contents`: solo i percorsi di un pacchetto contenuti; al ripristino passano dall'importazione
  dei pacchetti e **sostituiscono** i contenuti di quell'esame.
- `progress`: solo `progress/**.json`; al ripristino si aggiungono i file che mancano, mai
  sovrascritti (un secondo ripristino non cambia nulla).
- `settings`: un elenco fisso di preferenze; `identity`, `groups`, `history`: parte separata
  («Profilo, gruppi e storico»), spenta di base perché contiene chiavi. Il token di GitHub e l'id del
  dispositivo non entrano mai; se il backup porta un altro server GitHub, il token di qui si toglie.
  Della concentrazione si ripristina solo lo storico, mai un blocco in corso.


## Strada dello study day — `strade/<impronta>` e `studyday.json` (scritti dall'app, solo sul dispositivo)

Non stanno nel repository dei dati: la strada la prepara l'app di chi sceglie e arriva agli altri
telefoni del gruppo, a parti cifrate come le foto.

`studyday.json` tiene, per gruppo, le scelte firmate della settimana e il programma; per la persona,
i giorni segnati «non posso» e le risposte a «Quando ci sei?». Se si perde, si ricostruisce da quello
che mandano gli altri.

Nello stato di ognuno nel gruppo viaggia `sday` (ogni campo è facoltativo, le versioni vecchie
saltano quelli che non conoscono):

```json
{ "v": 1,
  "choices": [ … ],
  "off": ["2027-01-07"],
  "risposte": [ { "week": "2027-01-04", "at": 1798794000, "no": ["2027-01-07"] } ] }
```

- `v`: che cosa sa leggere chi manda; 1 = uno study day in un giorno qualsiasi. Finché un
  dispositivo del gruppo visto negli ultimi 14 giorni non lo ha, si sceglie solo da giovedì a sabato
  e in `off` vanno solo quei giorni.
- `choices`: le scelte firmate; `day` è un giorno qualsiasi di quella settimana, non già passato
  quando si è scelto (le versioni di prima accettano solo da giovedì a sabato).
- `off`: da oggi, i giorni in cui non si può, in ordine, al più 14. Il motivo non viaggia.
- `risposte`: al più due settimane. `week` è il lunedì, `at` quando si è risposto (da cinque giorni
  prima di quel lunedì, in UTC, alla fine della settimana; fuori di lì si scarta), `no` i giorni di
  quella settimana in cui non si può (assente = ci si è sempre). Per quei giorni vince su `off`; fra
  due dispositivi della stessa persona vale la `at` più alta.

Lo study day della settimana è uno: fra le scelte vale quella di chi ha vinto, ma se chi ha vinto
ha scelto senza rete e il secondo dopo, e qualcuno quello del secondo l'ha già fatto (lo dice
`trace_day` con una `trace` non vuota), resta quello del secondo — purché l'abbia scelto quando
toccava a chi l'ha scelto e la traccia sia di un'altra persona. La traccia non è firmata e non dice
di quale gruppo è: due persone d'accordo possono spostare il giorno, e chi sta in due gruppi può
far contare in uno lo studio dello stesso giorno fatto nell'altro.

Ogni file in `strade/` è una parte di al più 28 KB e si chiama come la sua impronta. La prima è
l'indice, con le impronte delle altre: messe in fila e aperte (deflate) danno un JSON.

```json
{
  "v": 1, "da": "Sapri", "a": "Capaccio Paestum", "m": 90573, "sec": 5255,
  "x": [0, 12.4], "y": [0, -3.1],
  "pezzi": [{ "da": 0, "a": 820, "t": "via", "c": 1, "lim": 50, "urb": 1, "n": "Via Nino Bixio" }],
  "segnali": [{ "s": 0, "k": "limite", "v": 50 }, { "s": 410, "k": "autovelox" }]
}
```

Le misure sono in metri dalla partenza; di lato, i numeri positivi stanno a sinistra di chi viaggia.

| campo | contenuto |
|---|---|
| `da`, `a`, `m`, `sec` | partenza, arrivo, lunghezza, secondi per farla tutta al limite |
| `x`, `y` | la linea, a est e a nord della partenza |
| `pezzi` | la strada da 0 a `m`, senza buchi: tipo `t` (`autostrada`, `superstrada`, `rampa`, `statale`, `provinciale`, `locale`, `via`), corsie `c`, limite `lim`, nome `n`, `sigla`; solo se veri `uno` (senso unico), `urb`, `gal`, `ponte`, `rot`, `ped`. `lim_v: 0` e `c_v: 0` = dedotti |
| `segnali` | `limite`, `semaforo`, `casello`, `uscita`, `direzioni`, `fiume`, `ferrovia`, `localita`, `autovelox` |
| `incroci` | `[metro, direzione in gradi da nord, larghezza]` delle strade che si staccano |
| `rotonde` | `[x, y, raggio, da, a]` |
| `lati` | negozi e posti: metro `s`, distanza `d`, tipo `k`, nome `n` |
| `palazzi`, `alti` | `[metro, distanza, larghezza, piani]` e, a pari posto, l'altezza in metri (0 = non si sa) |
| `fondo`, `tinte_vere` | che cosa c'è ai due lati (`l`: `sx`, `dx`) e di quali colori della tavolozza |
| `costa` | da un lato, ogni `p` metri: dove comincia la sabbia (`b`) e dove l'acqua (`m`); 1000 = lontana |
| `acque` | quadri di `n`×`n` celle da `p` metri: a corse, `a` terra, `b` mare, `c` sabbia, `d` lago o fiume |
| `orizzonte` | ogni `p` metri, `n` direzioni: altezza dei monti in decimi di grado |
| `quota` | altitudine ogni `p` metri |
| `pianta` | la zona vista dall'alto per la mappa |
| `dati` | fonti e licenze, da mostrare sempre |

Un campo sconosciuto si ignora; mancano sempre solo quelli che il servizio non ha dato. Quello che
arriva da un altro telefono si controlla prima di usarlo (`Tract::open`).
