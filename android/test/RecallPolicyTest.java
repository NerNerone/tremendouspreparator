package io.github.nernerone.tremendouspreparator;

/** Prova di RecallPolicy senza Android: `javac` + `java`, vedi .github/workflows/ci.yml. */
public class RecallPolicyTest {
    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }

    public static void main(String[] args) {
        int noon = 12 * 60;
        long[] at = {1000, 1390, 2440};
        check(RecallPolicy.quiet(23 * 60) && RecallPolicy.quiet(7 * 60 + 29), "notte");
        check(!RecallPolicy.quiet(7 * 60 + 30) && !RecallPolicy.quiet(22 * 60 + 59), "giorno");
        check(RecallPolicy.due(at, 999, noon) == -1, "non ancora");
        check(RecallPolicy.due(at, 1000, noon) == 0, "in orario");
        check(RecallPolicy.due(at, 1179, noon) == 0 && RecallPolicy.due(at, 1180, noon) == -1, "tre ore");
        check(RecallPolicy.due(new long[] {1000, 1100}, 1120, noon) == 1, "l'ultimo dei due");
        check(RecallPolicy.due(at, 1000, 23 * 60 + 5) == -1, "arrivato nel silenzio: niente");
        check(RecallPolicy.next(at, 1000) == 1390 && RecallPolicy.next(at, 2440) == -1, "finita la lista, silenzio");
        System.out.println("RecallPolicy ok");
    }
}
