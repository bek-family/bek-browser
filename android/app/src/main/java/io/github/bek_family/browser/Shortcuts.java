package io.github.bek_family.browser;

import android.app.Activity;
import android.content.Intent;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.graphics.drawable.Icon;
import android.widget.Toast;

/**
 * A Bek app put on the phone's home screen: a pinned shortcut, its icon
 * its letter on its colour as the start page draws its tile, that opens
 * the browser on the app alone (`BrowserActivity.OPEN_APP`).
 */
final class Shortcuts {
    /** An adaptive icon's side, and the part of it always seen, in dp. */
    private static final float SIDE_DP = 108f;
    private static final float LETTER_SHARE = 0.36f;

    private Shortcuts() {
    }

    /** The system asked to put `target`'s icon on the home screen; on the main thread. */
    static void pin(Activity activity, String target, String title, String letter, int color) {
        ShortcutManager shortcuts = activity.getSystemService(ShortcutManager.class);
        if (shortcuts == null || !shortcuts.isRequestPinShortcutSupported()) {
            Toast.makeText(activity, R.string.cannot_pin, Toast.LENGTH_SHORT).show();
            return;
        }
        Intent open = new Intent(activity, BrowserActivity.class)
            .setAction(BrowserActivity.OPEN_APP)
            .putExtra(BrowserActivity.EXTRA_APP, target);
        ShortcutInfo info = new ShortcutInfo.Builder(activity, "app:" + target)
            .setShortLabel(title)
            .setLongLabel(title)
            .setIcon(Icon.createWithAdaptiveBitmap(icon(activity, letter, color)))
            .setIntent(open)
            .build();
        shortcuts.requestPinShortcut(info, null);
    }

    /** The icon: `color` all over, `letter` in its middle, white. */
    private static Bitmap icon(Activity activity, String letter, int color) {
        float density = activity.getResources().getDisplayMetrics().density;
        int side = Math.round(SIDE_DP * density);
        Bitmap icon = Bitmap.createBitmap(side, side, Bitmap.Config.ARGB_8888);
        Canvas canvas = new Canvas(icon);
        canvas.drawColor(color);
        Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        paint.setColor(Color.WHITE);
        paint.setTextAlign(Paint.Align.CENTER);
        paint.setTypeface(Typeface.create(Typeface.DEFAULT, Typeface.BOLD));
        paint.setTextSize(side * LETTER_SHARE);
        Paint.FontMetrics metrics = paint.getFontMetrics();
        float baseline = side / 2f - (metrics.ascent + metrics.descent) / 2f;
        canvas.drawText(letter, side / 2f, baseline, paint);
        return icon;
    }
}
