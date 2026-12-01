package io.github.nernerone.tremendouspreparator;

/** Prova della regola di versione: java -cp <classi> io.github.nernerone.tremendouspreparator.UpdatePolicyTest */
public final class UpdatePolicyTest {
    static int failures = 0;

    static void check(boolean cond, String what) {
        if (!cond) {
            failures++;
            System.out.println("FALLITO: " + what);
        }
    }

    public static void main(String[] args) {
        long v020 = 16777728, v021 = 16777729;
        // beta su beta: stesso versionCode e stesso nome (il caso che si era rotto)
        check(UpdatePolicy.check(v021, v021, "0.2.1", "0.2.1") == null, "beta su beta, stesso versionCode");
        // versione nuova
        check(UpdatePolicy.check(v020, v021, "0.2.0", "0.2.1") == null, "versione più alta");
        // downgrade
        check(UpdatePolicy.check(v021, v020, "0.2.1", "0.2.0") != null, "downgrade rifiutato");
        // da stabile a beta (se un giorno il nome della beta portasse il numero di build)
        check(UpdatePolicy.check(v021, v021, "0.2.1", "0.2.1+130-abc") != null, "stabile → beta rifiutato");
        check(UpdatePolicy.check(v021, v021, "0.2.1+120-abc", "0.2.1+130-abc") == null, "beta con build nel nome");
        check(UpdatePolicy.check(v021, v021, null, null) == null, "nomi mancanti");
        if (failures > 0) {
            System.exit(1);
        }
        System.out.println("UpdatePolicy: tutte le prove superate");
    }
}
