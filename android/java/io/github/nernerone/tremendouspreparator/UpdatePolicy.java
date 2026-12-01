package io.github.nernerone.tremendouspreparator;

/**
 * Regola di versione per installare un aggiornamento, senza dipendenze da Android (provata con
 * android/test/UpdatePolicyTest.java nella CI).
 *
 * Le build beta hanno tutte lo stesso versionCode e versionName (quelli di Cargo.toml: il numero
 * di build sta solo nella versione interna dell'app), quindi un versionCode UGUALE va accettato:
 * che la build sia davvero più nuova lo verifica prima l'app sul manifest firmato (numero di build
 * strettamente maggiore). Qui si rifiutano solo i downgrade e il passaggio da stabile a beta.
 */
final class UpdatePolicy {
    private UpdatePolicy() {}

    /** {@code null} se l'aggiornamento si può installare, altrimenti il motivo del rifiuto. */
    static String check(long installedCode, long archiveCode, String installedName, String archiveName) {
        if (archiveCode < installedCode) {
            return "aggiornamento rifiutato: versione inferiore a quella installata";
        }
        String inst = installedName != null ? installedName : "";
        String arch = archiveName != null ? archiveName : "";
        if (!inst.contains("+") && arch.contains("+")) {
            return "aggiornamento rifiutato: impossibile sostituire una release stabile con una beta";
        }
        return null;
    }
}
