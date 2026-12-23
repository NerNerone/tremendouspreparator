package io.github.nernerone.tremendouspreparator;

/**
 * Quando mostrare un avviso di studio, in minuti (senza classi Android, per provarlo in CI).
 * Che cosa scrivere e in quali giorni lo decide Rust (crates/prep-core/src/recall.rs).
 */
final class RecallPolicy {
    private RecallPolicy() {}

    /** Un avviso in ritardo (telefono spento, risparmio energia) vale ancora per tanto. */
    static final long FRESH = 180;

    /** Ore di silenzio, 23:00–7:30: niente di niente. `m` = minuti dalla mezzanotte. */
    static boolean quiet(int m) {
        return m >= 23 * 60 || m < 7 * 60 + 30;
    }

    /** Indice dell'avviso da mostrare adesso: l'ultimo scattato, se è fresco. -1 = nessuno. */
    static int due(long[] at, long now, int minuteOfDay) {
        if (quiet(minuteOfDay)) return -1;
        int k = -1;
        for (int i = 0; i < at.length; i++) {
            if (at[i] <= now && now - at[i] < FRESH && (k < 0 || at[i] > at[k])) k = i;
        }
        return k;
    }

    /** Il prossimo istante della lista dopo `now`, o -1: finita la lista, silenzio. */
    static long next(long[] at, long now) {
        long best = -1;
        for (long t : at) {
            if (t > now && (best < 0 || t < best)) best = t;
        }
        return best;
    }
}
