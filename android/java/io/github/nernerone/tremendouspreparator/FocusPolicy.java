package io.github.nernerone.tremendouspreparator;

import java.util.Set;

/**
 * Regole della modalità concentrazione, senza dipendenze da Android (provate con
 * android/test/FocusPolicyTest.java).
 *
 * Il blocco vale fino a {@code until} (scelto all'avvio, non si annulla) e, dopo, finché la
 * sessione di studio è in corso: in pista o al pit stop. Libera il telefono solo «Termina»
 * (dopo la scadenza), come dice l'avviso: «… includila alla lista prima dell'avvio della
 * sessione o stoppa la sessione».
 */
final class FocusPolicy {
    private FocusPolicy() {}

    /** Il pit stop tiene il telefono bloccato come la pista (solo «Termina» lo libera). */
    static final boolean PIT_HOLDS = true;

    /** Mai libere durante il blocco, nemmeno ai box: impostazioni e installer delle app. */
    static final Set<String> GUARDED = new java.util.HashSet<>(java.util.Arrays.asList(
            "com.android.settings",
            "com.google.android.packageinstaller",
            "com.android.packageinstaller",
            "com.samsung.android.packageinstaller",
            "com.miui.securitycenter"));

    static final int IDLE = 0;
    static final int STUDYING = 1;
    static final int PIT = 2;

    /**
     * Con l'app davanti si dimentica l'app vista per ultima? Solo se è arrivata prima dell'ultimo
     * richiamo. L'importanza del processo può aggiornarsi in ritardo: un'app riaperta dopo il
     * richiamo va ricordata, perché il suo evento non si rilegge più e resterebbe libera.
     */
    static boolean forgetSeen(long seenAt, long lastBounce) {
        return seenAt <= lastBounce;
    }

    /** Il blocco è attivo. {@code armed} = la concentrazione è stata avviata e la sessione non è finita. */
    static boolean enforcing(long now, long until, boolean armed, int session) {
        if (now < until) return true;
        if (!armed) return false;
        return session == STUDYING || (session == PIT && PIT_HOLDS);
    }

    /**
     * «Non disturbare» acceso: se la persona l'ha chiesto, finché il blocco è attivo; ai box
     * con le app libere ({@code pitFree}) si spegne come il blocco e torna in pista.
     */
    static boolean wantsDnd(long now, long until, boolean armed, int session, boolean dnd, boolean pitFree) {
        if (!dnd || !enforcing(now, until, armed, session)) return false;
        return !(pitFree && session == PIT);
    }

    /**
     * Va riportata l'app in primo piano: blocco attivo, schermo sbloccato, nessuna chiamata,
     * e l'app davanti non è né questa, né una scelta dall'utente, né una di quelle sempre
     * permesse (telefono, sveglia, interfaccia di sistema).
     */
    static boolean shouldBlock(long now, long until, boolean armed, int session, String foreground,
                               boolean keyguardLocked, boolean inCall, String self,
                               Set<String> allowed, Set<String> always) {
        return shouldBlock(now, until, armed, session, foreground, keyguardLocked, inCall, self, allowed, always, false);
    }

    /**
     * Come sopra; con {@code pitFree} al pit stop le altre app sono libere (scelta dell'utente,
     * attiva di default): in pista torna il blocco.
     */
    static boolean shouldBlock(long now, long until, boolean armed, int session, String foreground,
                               boolean keyguardLocked, boolean inCall, String self,
                               Set<String> allowed, Set<String> always, boolean pitFree) {
        if (!enforcing(now, until, armed, session)) return false;
        // ai box con le app libere restano chiuse solo Impostazioni e installer: da lì si
        // disinstallerebbe l'app (o le si toglierebbero i permessi) prima della fine del blocco
        if (pitFree && session == PIT && !GUARDED.contains(foreground)) return false;
        if (keyguardLocked || inCall) return false;
        if (foreground == null || foreground.isEmpty()) return false;
        if (foreground.equals(self)) return false;
        if (allowed.contains(foreground) || always.contains(foreground)) return false;
        return true;
    }
}
