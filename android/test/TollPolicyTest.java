package io.github.nernerone.tremendouspreparator;

/** Prova di TollPolicy senza Android: `javac` + `java`, vedi .github/workflows/ci.yml. */
public class TollPolicyTest {
    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }

    public static void main(String[] args) {
        int noon = 12 * 60;
        int[] rest = {5, 6};
        long t = 1_000_000_000_000L;
        check(TollPolicy.asks(true, 0, noon, rest, 0, 0, t), "lunedì a mezzogiorno");
        check(!TollPolicy.asks(false, 0, noon, rest, 0, 0, t), "app qualsiasi");
        check(!TollPolicy.asks(true, 6, noon, rest, 0, 0, t), "riposo");
        check(!TollPolicy.asks(true, 0, 23 * 60, rest, 0, 0, t), "notte");
        check(!TollPolicy.asks(true, 0, noon, rest, 5, 0, t), "cinque al giorno");
        check(!TollPolicy.asks(true, 0, noon, rest, 1, t - 60_000, t), "appena passato");
        check(TollPolicy.asks(true, 0, noon, rest, 1, t - TollPolicy.AWAY_MS, t), "via da dieci minuti");
        check(TollPolicy.asks(true, 0, noon, rest, 1, t + 5, t), "orologio indietro");
        System.out.println("TollPolicy ok");
    }
}
