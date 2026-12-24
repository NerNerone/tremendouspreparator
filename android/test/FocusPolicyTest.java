package io.github.nernerone.tremendouspreparator;

import java.util.Set;

/** Prova delle regole: java -cp <classi> io.github.nernerone.tremendouspreparator.FocusPolicyTest */
public final class FocusPolicyTest {
    static int failures = 0;

    static void check(boolean cond, String what) {
        if (!cond) {
            failures++;
            System.out.println("FALLITO: " + what);
        }
    }

    public static void main(String[] args) {
        String self = "io.github.nernerone.tremendouspreparator";
        Set<String> allowed = Set.of("org.wikipedia");
        Set<String> always = Set.of("com.google.android.dialer", "com.android.systemui", "com.google.android.deskclock");
        long now = 1_000_000, before = now + 60_000, after = now - 1;
        String insta = "com.instagram.android", launcher = "com.google.android.apps.nexuslauncher";
        // blocco a tempo attivo, al pit stop: bloccato
        check(FocusPolicy.shouldBlock(now, before, true, FocusPolicy.PIT, insta, false, false, self, allowed, always), "tempo + pit stop");
        // con le app libere al pit stop: ai box si usa tutto, in pista no
        check(!FocusPolicy.shouldBlock(now, before, true, FocusPolicy.PIT, insta, false, false, self, allowed, always, true), "pit stop libero");
        check(FocusPolicy.shouldBlock(now, before, true, FocusPolicy.PIT, "com.android.settings", false, false, self, allowed, always, true), "pit stop libero ma non Impostazioni");
        check(FocusPolicy.shouldBlock(now, before, true, FocusPolicy.STUDYING, insta, false, false, self, allowed, always, true), "pista con pit stop libero");
        // «Non disturbare»: solo se chiesto, durante il blocco, spento ai box con le app libere
        check(FocusPolicy.forgetSeen(1_000, 2_000), "app vista prima del richiamo: con la nostra davanti si dimentica");
        check(!FocusPolicy.forgetSeen(3_000, 2_000), "app riaperta dopo il richiamo: si ricorda");
        check(!FocusPolicy.forgetSeen(3_000, 0), "mai richiamato: si ricorda");

        check(FocusPolicy.wantsDnd(now, before, true, FocusPolicy.STUDYING, true, true), "dnd in pista");
        check(!FocusPolicy.wantsDnd(now, before, true, FocusPolicy.STUDYING, false, true), "dnd non chiesto");
        check(!FocusPolicy.wantsDnd(now, before, true, FocusPolicy.PIT, true, true), "dnd ai box liberi");
        check(FocusPolicy.wantsDnd(now, before, true, FocusPolicy.PIT, true, false), "dnd ai box bloccati");
        check(FocusPolicy.wantsDnd(now, before, false, FocusPolicy.IDLE, true, true), "dnd fino alla scadenza");
        check(!FocusPolicy.wantsDnd(now, after, false, FocusPolicy.IDLE, true, true), "dnd dopo la fine");
        check(FocusPolicy.wantsDnd(now, after, true, FocusPolicy.STUDYING, true, true), "dnd scaduto ma in pista");
        // blocco a tempo attivo anche dopo «Termina»
        check(FocusPolicy.shouldBlock(now, before, false, FocusPolicy.IDLE, launcher, false, false, self, allowed, always), "tempo + terminata: anche la home");
        // tempo scaduto, si studia ancora: bloccato
        check(FocusPolicy.shouldBlock(now, after, true, FocusPolicy.STUDYING, insta, false, false, self, allowed, always), "scaduto + in pista");
        // tempo scaduto e sessione terminata: libero
        check(!FocusPolicy.shouldBlock(now, after, false, FocusPolicy.IDLE, insta, false, false, self, allowed, always), "scaduto + terminata");
        // mai avviata: studiare non blocca il telefono
        check(!FocusPolicy.shouldBlock(now, 0, false, FocusPolicy.STUDYING, insta, false, false, self, allowed, always), "mai avviata");
        // app permesse e sempre permesse
        check(!FocusPolicy.shouldBlock(now, before, true, FocusPolicy.STUDYING, "org.wikipedia", false, false, self, allowed, always), "app scelta");
        check(!FocusPolicy.shouldBlock(now, before, true, FocusPolicy.STUDYING, "com.google.android.dialer", false, false, self, allowed, always), "telefono");
        check(!FocusPolicy.shouldBlock(now, before, true, FocusPolicy.STUDYING, self, false, false, self, allowed, always), "se stessa");
        check(!FocusPolicy.shouldBlock(now, before, true, FocusPolicy.STUDYING, "com.google.android.deskclock", false, false, self, allowed, always), "sveglia");
        // in chiamata o a schermo bloccato: nessun intervento
        check(!FocusPolicy.shouldBlock(now, before, true, FocusPolicy.STUDYING, insta, false, true, self, allowed, always), "in chiamata");
        check(!FocusPolicy.shouldBlock(now, before, true, FocusPolicy.STUDYING, insta, true, false, self, allowed, always), "schermo bloccato");
        // nessuna app nota in primo piano: nessun intervento
        check(!FocusPolicy.shouldBlock(now, before, true, FocusPolicy.STUDYING, null, false, false, self, allowed, always), "sconosciuta");
        if (failures > 0) {
            System.out.println(failures + " prove fallite");
            System.exit(1);
        }
        System.out.println("FocusPolicy: tutte le prove superate");
    }
}
