package io.github.nernerone.tremendouspreparator;

import android.app.Notification;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.drawable.Drawable;
import android.util.DisplayMetrics;
import android.view.View;
import android.widget.RemoteViews;
import java.io.File;
import java.util.List;

/**
 * La barra delle notifiche col proprio mezzo (studio, concentrazione, piano di oggi): il mezzo sta
 * nel punto a cui si è arrivati, corre mentre si studia e sta fermo ai box.
 *
 * <p>I fotogrammi li fa scorrere il sistema (ViewFlipper), non l'app: l'app in sottofondo viene
 * congelata da Android, e ripubblicando la notifica a ogni fotogramma il mezzo si fermava appena
 * se ne usciva. Così non si consuma niente a tendina chiusa. Una notifica con un contenuto suo non
 * può essere un «aggiornamento in tempo reale» di Android 16: lì le viste sono solo quelle del
 * sistema, senza animazioni.
 */
final class NotifyBar {
    private NotifyBar() {}

    /** Fotogrammi di corsa nel layout. */
    private static final int FRAMES = 4;
    private static final String[] RUN = {"corsa0", "corsa1", "corsa2", "corsa3"};
    /** Altezza della barra col mezzo e della sola barra (dp). */
    private static final float HIGH = 28;
    private static final float THICK = 6;
    /** Margini della notifica attorno al contenuto (dp, circa: l'immagine si adatta). */
    private static final float SIDES = 88;

    /** Il fotogramma `k` disegnato dall'app («fermo» = -1); null se non c'è. */
    private static Bitmap car(Context c, int k) {
        String name = k < 0 ? "fermo" : String.valueOf(k);
        return BitmapFactory.decodeFile(new File(c.getFilesDir(), "notifica/mezzo-" + name + ".png").getPath());
    }

    /**
     * Mette titolo, righe e barra nella notifica. Spicchi {lunghezza, colore}: pieni fin dove si è
     * arrivati, poi sbiaditi. `ink` = colore delle scritte (0 = quello del sistema). Falso se non
     * riesce: resta la notifica normale.
     */
    static boolean apply(Context c, Notification.Builder b, String title, String lines, int progress, List<int[]> parts,
                         int color, boolean run, int ink) {
        try {
            int layout = id(c, "layout", "notifica_mezzo");
            if (layout == 0 || parts.isEmpty()) return false;
            Bitmap[] bars = bars(c, progress, parts, color, run);
            // chiusa c'è posto per una riga e la barra
            RemoteViews small = views(c, layout, title, null, bars, ink);
            RemoteViews big = views(c, layout, title, lines, bars, ink);
            b.setCustomContentView(small).setCustomBigContentView(big).setStyle(new Notification.DecoratedCustomViewStyle());
            return true;
        } catch (Exception | OutOfMemoryError e) {
            return false;
        }
    }

    private static int id(Context c, String type, String name) {
        return c.getResources().getIdentifier(name, type, c.getPackageName());
    }

    private static RemoteViews views(Context c, int layout, String title, String lines, Bitmap[] bars, int ink) {
        RemoteViews v = new RemoteViews(c.getPackageName(), layout);
        int t = id(c, "id", "titolo");
        int r = id(c, "id", "righe");
        v.setTextViewText(t, title);
        boolean text = lines != null && !lines.isEmpty();
        v.setViewVisibility(r, text ? View.VISIBLE : View.GONE);
        if (text) v.setTextViewText(r, lines);
        if (ink != 0) {
            v.setTextColor(t, ink);
            v.setTextColor(r, ink);
        }
        boolean run = bars.length == FRAMES;
        v.setViewVisibility(id(c, "id", "fermo"), run ? View.GONE : View.VISIBLE);
        v.setViewVisibility(id(c, "id", "corsa"), run ? View.VISIBLE : View.GONE);
        if (run) {
            for (int k = 0; k < FRAMES; k++) v.setImageViewBitmap(id(c, "id", RUN[k]), bars[k]);
        } else {
            v.setImageViewBitmap(id(c, "id", "fermo"), bars[0]);
        }
        return v;
    }

    /** La barra intera, una volta per fotogramma di corsa (o una sola da fermo). */
    private static Bitmap[] bars(Context c, int progress, List<int[]> parts, int color, boolean run) {
        Bitmap[] cars = new Bitmap[run ? FRAMES : 1];
        for (int k = 0; k < cars.length; k++) {
            cars[k] = car(c, run ? k : -1);
            if (cars[k] == null) {
                // fotogrammi mancanti: la monoposto stilizzata, ferma
                cars = new Bitmap[] {null};
                break;
            }
        }
        DisplayMetrics m = c.getResources().getDisplayMetrics();
        float d = Math.min(3f, m.density);
        float wide = Math.min(480, Math.min(m.widthPixels, m.heightPixels) / m.density) - SIDES;
        int w = Math.max(1, Math.round(Math.max(160, wide) * d));
        int h = Math.round(HIGH * d);
        Bitmap[] out = new Bitmap[cars.length];
        for (int k = 0; k < out.length; k++) {
            out[k] = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888);
            draw(c, new Canvas(out[k]), w, h, d, progress, parts, color, cars[k]);
        }
        return out;
    }

    private static void draw(Context c, Canvas cv, int w, int h, float d, int progress, List<int[]> parts, int color, Bitmap car) {
        int max = 0;
        for (int[] p : parts) max += p[0];
        max = Math.max(1, max);
        float gap = parts.size() > 1 ? 3 * d : 0;
        float room = w - gap * (parts.size() - 1);
        float thick = THICK * d;
        float top = (h - thick) / 2;
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        float x = 0;
        float here = 0;
        int done = 0;
        for (int[] p : parts) {
            float len = room * p[0] / max;
            RectF box = new RectF(x, top, x + len, top + thick);
            paint.setColor(Color.argb(80, Color.red(p[1]), Color.green(p[1]), Color.blue(p[1])));
            cv.drawRoundRect(box, thick / 2, thick / 2, paint);
            float part = Math.max(0, Math.min(1, (progress - done) / (float) Math.max(1, p[0])));
            if (part > 0) {
                cv.save();
                cv.clipRect(x, 0, x + len * part, h);
                paint.setColor(p[1] | 0xff000000);
                cv.drawRoundRect(box, thick / 2, thick / 2, paint);
                cv.restore();
                here = x + len * part;
            }
            x += len + gap;
            done += p[0];
        }
        // il mezzo, col centro sul punto a cui si è arrivati e sempre tutto dentro la barra
        if (car != null) {
            float cw = car.getWidth() * h / (float) car.getHeight();
            float left = Math.max(0, Math.min(w - cw, here - cw / 2));
            // pixel netti (pennello nuovo: quello della barra è mezzo trasparente)
            Paint px = new Paint();
            px.setFilterBitmap(false);
            cv.drawBitmap(car, null, new RectF(left, 0, left + cw, h), px);
            return;
        }
        Drawable icon = c.getDrawable(id(c, "drawable", "ic_car"));
        if (icon == null) return;
        int left = Math.round(Math.max(0, Math.min(w - h, here - h / 2f)));
        icon.mutate().setTint(color | 0xff000000);
        icon.setBounds(left, 0, left + h, h);
        icon.draw(cv);
    }
}
