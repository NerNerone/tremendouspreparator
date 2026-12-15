# 5 I libri: content/books.json e i capitoli

I libri sono capitoli Markdown da leggere nell'app; le domande ci rimandano con `ref`.

## 5.1 Il catalogo

```
{ "schema": 1, "books": [
  { "id": "fis-dispense", "subject": "fis", "title": "Dispense di fisica", "author": "…",
    "chapters": [
      { "file": "books/fisica/dispense/02-cinematica.md", "title": "2 Cinematica",
        "topics": ["fis-u1-t1", "fis-u1-t2"] }
    ] }
] }
```

`topics` dice quali argomenti tratta il capitolo: serve ai rimandi delle domande che non hanno `ref`. Per rimandi più precisi aggiungi `"sections": [ { "section": "2.3", "topics": ["fis-u1-t2"] } ]`.

Se aggiungi un capitolo `.md` da solo dalla pagina *Gestisci contenuti*, l'app lo mette nel libro «Materiale importato» della materia aperta in Studio.

## 5.2 Scrivere un capitolo

Un capitolo d'esempio con tutto quello che il lettore riconosce:

```
<!-- p. 24 -->
# 2 Cinematica

## 2.3 Moto uniformemente accelerato

Testo normale, con **grassetto** e *corsivo*. Una formula nel testo: $v = v_0 + a t$.

$$
s = v_0 t + \frac{1}{2} a t^2
$$

- un elenco puntato
1. un elenco numerato

| Grandezza | Unità |
| --- | --- |
| velocità | m/s |

> [!NOTE] Da ricordare
> L'accelerazione è costante.

![Figura 2.1: grafico s-t](books/fisica/dispense/fig/2-1.svg)
```

- Titoli con la numerazione del libro (`#` capitolo, `##` sezione, `###` sottosezione): il lettore divide il capitolo in sezioni ai titoli.
- Il segnaposto di pagina riporta la pagina del libro originale: lo inserisce la conversione dai PDF e serve a `page` nei rimandi.
- Riquadri: `NOTE`, `TIP`, `IMPORTANT`, `WARNING`, `CAUTION`, con un titolo facoltativo dopo.
- Formule in LaTeX, tra un dollaro nel testo e tra due dollari su righe proprie per quelle grandi: l'app le mostra con simboli, apici e pedici.
- Figure: `![didascalia]()` dove sta la figura. Salvando il capitolo l'app le dà un posto accanto al capitolo (`…/fig/<capitolo>-1.svg`, `-2.svg`, …): nel creatore ogni capitolo elenca le sue figure, da far ridisegnare all'AI e incollare; in alternativa da *Gestisci contenuti* si aggiunge un file `.svg` con lo stesso nome e va al suo posto. Solo SVG; finché manca l'immagine resta la didascalia.

## 5.3 Il formulario di un'unità

Per ogni unità si può scrivere un formulario: le formule, le costanti e i termini da tenere sott'occhio mentre si fanno i quiz. È un file Markdown per unità, `content/formulari/<id unità>.md` (es. `content/formulari/fis-u2.md`), con un titolo `##` per argomento:

```
# Formulario · Cinematica

Costanti dell'unità: $g = 9{,}81\ \text{m/s}^2$.

## Moto rettilineo uniforme

- **Velocità costante**: lo spazio cresce in modo lineare.

$$s = s_0 + v\,t$$

## fis-u2-t2 Caduta libera

$$v = g\,t \qquad h = \tfrac{1}{2}\,g\,t^2$$
```

- Il titolo `##` è il **nome dell'argomento** come in `syllabus.json` (maiuscole e accenti non contano) oppure comincia con il suo **id**. Il testo prima del primo `##` vale per tutta l'unità.
- Si scrive come un capitolo (5.2): grassetto, elenchi, tabelle, riquadri e formule LaTeX. Le formule su righe proprie (`$$…$$`) diventano immagini con `tools/mathsvg.mjs`, come nei libri: nell'app quelle più larghe dello schermo si scorrono di lato e un tocco le apre ingrandite.
- Nell'app si apre sulla sezione dell'argomento: dal foglio «Come vuoi studiarlo?» dell'argomento, dalla pagina dell'unità (pulsante **Formulario**) e durante allenamenti e ripassi con il pulsante Σ in alto (non nelle simulazioni). Sotto il 30% di padronanza è in evidenza.
- Senza formulario l'app ne mostra uno fatto con le flashcard dell'argomento, con gli strumenti della materia.
- Per aggiungerlo da *Gestisci contenuti* chiama il file `formulario-<id unità>.md` (es. `formulario-fis-u2.md`). Il controllo dei contenuti (`prep validate`) segnala i titoli che non sono argomenti dell'unità e i file di unità che non esistono. Per scriverlo con un'AI c'è il prompt 8.10.
