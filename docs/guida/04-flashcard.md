# 4 Le flashcard (cartella content/flashcards)

```
{ "schema": 1, "cards": [
  { "id": "fis-u1-c001", "topic": "fis-u1-t1",
    "front": "Velocità media",
    "back": "Spazio percorso diviso il tempo impiegato: v = Δs / Δt (m/s).",
    "source": "Dispense di cinematica" }
] }
```

- `front`: la domanda o il termine; `back`: la risposta, breve e completa.
- Facoltativo `ref` verso il libro, come per le domande (capitolo 3.4).
- Facoltative le figure, come per le domande (capitolo 3.6): `figure` sul fronte (es. «Che struttura è questa?»), `back_figure` sul retro, dopo aver girato la carta (es. lo schema che illustra la risposta), `figure_alt` per la didascalia. Senza `back_figure` il retro mostra di nuovo la figura del fronte.
- Una carta, un'informazione: definizioni, formule con il significato dei simboli, eccezioni, confronti.
- Prima di girare la carta, l'app invita a spiegare la risposta a parole: retro chiari e autosufficienti aiutano a confrontarsi.

## Termini da fissare

Oltre ai mazzi del pacchetto, la pagina Flashcard ha un mazzo che si fa da solo: **Termini da fissare**. Ci entrano i completamenti a parole (non quelli numerici) sbagliati, saltati o «Non lo so» negli ultimi 7 giorni, più quelli che aggiungi con «Aggiungi ai termini» dopo una risposta. Non serve scrivere niente nel pacchetto: davanti c'è la frase della domanda con lo spazio, dietro la risposta e la prima frase della spiegazione. Per questo conviene che `explanation` di un completamento cominci con una frase breve che dice il punto.
