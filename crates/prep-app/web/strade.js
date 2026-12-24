// Le richieste per le strade dello study day (vedi src/strade.rs), con le stesse buone maniere della
// versione nativa: quante insieme, quanto fra l'una e l'altra, un tetto al giorno, riposo quando un
// servizio dice «piano» o non risponde.
const SERVIZI = {
  "valhalla1.openstreetmap.de": { insieme: 1, passo: 1100, giorno: 60, limite: 40 },
  "tiles.openfreemap.org": { insieme: 4, passo: 60, giorno: 1500, limite: 25 },
  "tiles.maps.eox.at": { insieme: 2, passo: 150, giorno: 400, limite: 15 },
  "esa-worldcover.s3.eu-central-1.amazonaws.com": { insieme: 2, passo: 100, giorno: 120, limite: 20 },
  "s3.amazonaws.com": { insieme: 2, passo: 100, giorno: 120, limite: 20 },
};
const stati = {};
const dormi = (ms) => new Promise((k) => setTimeout(k, ms));

async function entra(q) {
  if (q.dentro >= q.r.insieme) await new Promise((k) => q.coda.push(k));
  else q.dentro++;
}

function esci(q) {
  const k = q.coda.shift();
  if (k) k();
  else q.dentro--;
}

async function una(q, url, opz) {
  for (let giro = 0; giro < 3; giro++) {
    if (Date.now() < q.fermo) return null;
    const oggi = Math.floor(Date.now() / 864e5);
    if (q.giorno !== oggi) {
      q.giorno = oggi;
      q.fatte = 0;
    }
    if (q.fatte >= q.r.giorno) return null;
    q.fatte++;
    const via = Math.max(Date.now(), q.prossima);
    q.prossima = via + q.r.passo;
    if (via > Date.now()) await dormi(via - Date.now());
    let stato = 0;
    let dopo = 0;
    try {
      const r = await fetch(url, { ...opz, signal: AbortSignal.timeout(q.r.limite * 1000) });
      stato = r.status;
      dopo = parseInt(r.headers.get("retry-after") || "0", 10) || 0;
      if (stato === 200 || stato === 206) {
        const b = new Uint8Array(await r.arrayBuffer());
        q.male = 0;
        return b;
      }
    } catch (e) {
      stato = 0;
    }
    if (stato === 400 || stato === 404) return null;
    if (stato === 401 || stato === 403) {
      q.fermo = Date.now() + 36e5;
      return null;
    }
    q.male++;
    if (stato === 429 || (stato === 503 && dopo)) {
      q.fermo = Date.now() + Math.min(3600, Math.max(dopo || 60, 30)) * 1000 * Math.min(8, q.male);
      return null;
    }
    if (q.male >= 4) {
      q.fermo = Date.now() + 9e5;
      return null;
    }
    if (giro < 2) await dormi(2000 + giro * 6000);
  }
  return null;
}

export async function prendi_js(url, corpo, pezzo) {
  const host = new URL(url).hostname;
  const r = SERVIZI[host];
  if (!r) return null;
  const q = (stati[host] ??= { r, dentro: 0, coda: [], fatte: 0, giorno: 0, prossima: 0, fermo: 0, male: 0 });
  const opz = corpo
    ? { method: "POST", body: corpo, headers: { "Content-Type": "application/json" } }
    : pezzo
      ? { headers: { Range: pezzo } }
      : {};
  await entra(q);
  try {
    return await una(q, url, { ...opz, credentials: "omit" });
  } finally {
    esci(q);
  }
}
