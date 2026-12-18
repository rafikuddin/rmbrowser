package app.rmbrowser;

import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.view.View;

/** Takes a small picture of a page for its card in the tab switcher. Pictures stay in memory: they are never written to disk. */
final class Thumbs {
    private Thumbs() {}

    /**
     * The top of the view, scaled to the size of a card's picture, or null when the view has no size yet or nothing was
     * drawn (the card then shows a letter instead).
     */
    static Bitmap capture(View v) {
        int w = v.getWidth(), h = v.getHeight();
        if (w <= 0 || h <= 0) return null;
        int tw = TabSwitcher.THUMB_W, th = TabSwitcher.thumbHeight(tw);
        Bitmap b = Bitmap.createBitmap(tw, th, Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(b);
        float s = (float) tw / w;
        c.scale(s, s);
        v.draw(c);
        int[] px = new int[25];
        for (int i = 0; i < 5; i++) {
            for (int j = 0; j < 5; j++) px[i * 5 + j] = b.getPixel(j * (tw - 1) / 4, i * (th - 1) / 4);
        }
        if (TabSwitcher.looksBlank(px)) {
            b.recycle();
            return null;
        }
        return b;
    }
}
