package io.github.nernerone.tremendouspreparator;

/**
 * Quando chiedere il pedaggio, senza classi Android (provato in CI con TollPolicyTest).
 * Quali app e in quali giorni lo decide Rust (crates/prep-core/src/nudge.rs).
 */
final class TollPolicy {
    private TollPolicy() {}

    /** Secondi prima di poter aprire lo stesso. */
    static final int WAIT = 10;
    /** Al massimo tante volte al giorno, tutte le app insieme. */
    static final int PER_DAY = 5;
    /** Passato il pedaggio, l'app è libera; si richiede dopo tanto tempo che non è davanti. */
    static final long AWAY_MS = 10 * 60_000;

    /**
     * L'app appena arrivata davanti paga? {@code day} = 0 lunedì … 6 domenica, {@code minute} =
     * minuti dalla mezzanotte, {@code rest} = giorni di riposo, {@code count} = pedaggi di oggi,
     * {@code lastSeen} = ultimo istante in cui è stata usata dopo un passaggio (0 = mai).
     */
    static boolean asks(boolean isToll, int day, int minute, int[] rest, int count, long lastSeen, long now) {
        if (!isToll || count >= PER_DAY || RecallPolicy.quiet(minute)) return false;
        for (int r : rest) if (r == day) return false;
        // orologio spostato indietro: come mai vista
        return lastSeen == 0 || now < lastSeen || now - lastSeen >= AWAY_MS;
    }
}
