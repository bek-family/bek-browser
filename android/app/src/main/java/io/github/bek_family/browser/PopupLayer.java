package io.github.bek_family.browser;

import android.app.Activity;
import android.graphics.Bitmap;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.ImageView;

import java.nio.ByteBuffer;

/**
 * A popup of the bar (the menu, the address's suggestions) shown over a
 * web page, which would cover it where the browser draws it: its pixels in
 * a layer over the whole window, above the WebViews. The layer hands every
 * touch on it to the browser, as if the page were not there: on the popup
 * it presses its items, beside it it closes it. On the main thread.
 */
final class PopupLayer {
    private final Activity activity;
    private final View.OnTouchListener through;
    private FrameLayout layer;
    private ImageView picture;

    PopupLayer(Activity activity, View.OnTouchListener through) {
        this.activity = activity;
        this.through = through;
    }

    /**
     * The popup shown at (`x`, `y`), `width` by `height` pixels of
     * premultiplied RGBA, as the browser draws it.
     */
    void show(int x, int y, int width, int height, byte[] rgba) {
        if (layer == null) {
            layer = new FrameLayout(activity);
            layer.setOnTouchListener(through);
            picture = new ImageView(activity);
            layer.addView(picture);
            activity.addContentView(layer, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        }
        Bitmap pixels = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888);
        pixels.copyPixelsFromBuffer(ByteBuffer.wrap(rgba));
        picture.setImageBitmap(pixels);
        FrameLayout.LayoutParams place = new FrameLayout.LayoutParams(width, height);
        place.leftMargin = x;
        place.topMargin = y;
        picture.setLayoutParams(place);
        layer.setVisibility(View.VISIBLE);
        // Above the pages, those opened since too.
        layer.bringToFront();
    }

    void hide() {
        if (layer != null) {
            layer.setVisibility(View.GONE);
            picture.setImageBitmap(null);
        }
    }
}
