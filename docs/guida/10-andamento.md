# 10 Leggere l'andamento (per l'AI che fa da tutor)

Che cosa sa l'app di chi studia, dove sta scritto e come tirarne fuori una revisione utile. I formati
sono in `docs/FORMATI.md`; qui c'è che cosa significano.

## 10.1 Da dove si comincia

In quest'ordine:

1. `prep -- report .` (e `--json`): preparazione, errori, tempi, simulazioni, già calcolati con le
   stesse regole dell'app. Non rifare i conti a mano.
2. `content/syllabus.json`: che cosa chiede l'esame. Unità e `cfu` dicono quanto pesa ogni cosa,
   `exam` com'è fatta la prova e, in `dates`, quando si fa.
3. `prep -- plan .`: che cosa si è deciso di fare, giorno per giorno. Poi `progress/goals/` per gli
   obiettivi confermati.
4. `progress/esiti/`, se c'è: com'è andata agli appelli veri. **Vale più di ogni stima.**

## 10.2 Studiare il pacchetto prima di giudicare

- **Copertura del materiale**: argomenti senza domande («SCOPERTO» in `prep -- stats .`) o con poche. Se
  manca il materiale, uno 0% non è una lacuna di chi studia.
- **Peso**: ordina per `cfu` × quello che manca. Un'unità da 1,2 CFU al 20% rende più di una da 0,4
  al 60%.
- **Prerequisiti**: l'ordine delle unità di solito è l'ordine del libro. Se sbaglia i tamponi, guarda
  prima pH e concentrazioni.
- **Fonti**: l'inizio dell'id dopo la materia dice da dove viene la domanda (`source_priority`).
  Andare bene su domande scritte dall'AI e male su quelle ufficiali vuol dire che il pacchetto è più
  facile dell'esame: dillo, e proponi le prove vere.
- Prima di dire che un errore è suo, **risolvi la domanda**: la chiave può essere sbagliata.

## 10.3 Che cosa vuol dire una percentuale

Una risposta giusta e sicura vale 1, giusta ma «insicura» 0,5, sbagliata o saltata 0. Contano le
ultime 3 prove di ogni domanda (0,6 · 0,3 · 0,1). Le flashcard pesano la metà.

**Argomento = accuratezza × copertura**, dove la copertura è piena con 6 domande diverse. Quindi:

| nel report | vuol dire | da proporre |
|---|---|---|
| `cop` bassa, `prove` 1–3 | quasi non affrontato: la percentuale non dice nulla | teoria, poi un primo giro |
| `cop` 100%, `acc` bassa | studiato e non capito | tornare al libro, non altre domande |
| `acc` alta, `insic.` molte | lo sa ma non si fida | ripasso breve, spiegare a parole |
| `acc` alta, `t medio` sopra il ritmo d'esame | sa, ma lento | allenamento a tempo |
| `non s.` molte | lacune dichiarate | teoria e flashcard |

Unità = media degli argomenti; materia = media delle unità pesata sui CFU. La tua `mastery` in
`assessment.json` vale come 4 risposte e poi si aggiorna da sola: scrivila solo dove hai una ragione
che la formula non vede.

## 10.4 L'andamento nel tempo

Guarda le sessioni per giorno, non solo il totale:

- **Ritmo**: quanti giorni su sette, a che ora, quanto di fila. Un calo dopo un giorno pesante è un
  piano troppo carico.
- **Ritenzione**: la stessa domanda giusta e poi sbagliata dopo giorni non è peggiorata, è stata
  dimenticata: ripassi più vicini.
- **Fretta**: errori con `secs` di pochi secondi, `read_secs` quasi zero, `skip_read`. Rispondere
  tanto non è studiare: dillo coi numeri.
- **Tipi di errore** (`why`): `distrazione` e `calcolo` si curano con esercizio a tempo; `lacuna` e
  `tranello` con la teoria.
- **Piano contro fatto**: gli stessi argomenti rimandati tre volte sono quelli che pesano. Falli
  piccoli e mettili per primi.
- **Simulazioni**: valgono più degli allenamenti, materia per materia. Confrontale solo a parità di
  forma (`minutes`, numero di domande).
- `drill` e `terms` sono ripetizioni a caldo: tempo di studio, mai prova di sapere.

## 10.5 Quello che non puoi vedere

Queste cose restano sui dispositivi: se ti servono, **chiedile**, non dedurle.

- **Calendario**: gli appelli aggiunti a mano, a quale si punta, la scadenza dell'iscrizione, gli
  altri esami e le ore libere della settimana (`agenda.json`). Prima di fare un piano chiedi: «A
  quale appello punti? Hai altri esami vicini? Quanto tempo hai davvero, giorno per giorno?»
- **Giorni di riposo, serie di giorni, richiami**: li sceglie chi studia. La serie conta 5 risposte
  o 25 minuti di cronometro al giorno: è costanza, non preparazione.
- **Concentrazione e cronometro**: il tempo sul libro non è nelle sessioni. Poche sessioni non
  vogliono dire poco studio.
- **Squadra, punti, study day**: un gioco sul tempo di studio. Non usarli mai per giudicare la
  preparazione, né per confrontare chi studia con gli altri.

## 10.6 Dopo un appello vero

Quando arrivano compito ed esito, scrivili in `progress/esiti/<data>-<nome>.json` (formato in
`docs/FORMATI.md`): risposta per risposta, con l'argomento. Poi:

1. confronta punteggio atteso ed esito, per materia: se l'app prevedeva molto di più, cerca perché
   (domande troppo facili, fretta, argomenti mai visti);
2. aggiungi le domande della prova al pacchetto, come prova ufficiale (`official`);
3. rifai `assessment.json` e il piano partendo da lì.

## 10.7 Come si scrive una revisione

- **Prima la risposta**: a che punto è rispetto alla soglia, e se è in tempo.
- Al massimo 3 cose da cambiare, ognuna con il numero che la giustifica e con che cosa fare domani.
- Di' che cosa va bene, se va bene davvero.
- Di' quanto ne sei sicuro: con 2 prove su un argomento non lo sai, e va detto.
- Niente rimproveri e niente promesse. Se la data non è realistica, dillo e proponi l'alternativa:
  meno materie a questo appello, o il prossimo.
- Il piano dev'essere fattibile: minuti veri, un giorno più leggero a settimana, ripasso ogni giorno,
  simulazioni alla fine.
