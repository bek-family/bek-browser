package io.github.bek_family.browser;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Bitmap;
import android.net.Uri;
import android.view.View;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;

import java.util.HashMap;
import java.util.Map;

/**
 * The web's pages, one WebView a tab, over the page's place on the screen:
 * the one of the tab in front shown, the others kept behind it, as the
 * desktop's stack keeps WebKitGTK's. The native side asks what each page
 * says of itself (its address, title, how far it loaded, where it can go)
 * rather than being told: it asks while a page is in front. Every method
 * but `news` runs on the main thread, as a WebView's must.
 */
final class WebPanes {
    /** What `go` sends a page to. */
    static final int BACK = 0;
    static final int FORWARD = 1;
    static final int RELOAD = 2;
    static final int STOP = 3;

    /** A tab's page, and what it last said of itself. */
    private static final class Pane {
        final WebView view;
        String address = "";
        String title = "";
        int progress = 100;
        boolean loading;
        /** Whether it can go back, or forward: read on the main thread. */
        boolean back;
        boolean forward;
        /** An app's component a link led to, not loaded as a page. */
        String app;
        boolean changed = true;

        Pane(WebView view) {
            this.view = view;
        }
    }

    private final Activity activity;
    private final Map<Long, Pane> panes = new HashMap<>();
    private int x;
    private int y;
    private int width = 1;
    private int height = 1;
    private long shown = -1;

    WebPanes(Activity activity) {
        this.activity = activity;
    }

    /** A page made for `tab`, loading `uri`, behind the others until shown. */
    @SuppressLint("SetJavaScriptEnabled")
    void open(long tab, String uri) {
        close(tab);
        WebView view = new WebView(activity);
        WebSettings settings = view.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setSupportMultipleWindows(false);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        Pane pane = new Pane(view);
        view.setWebViewClient(client(pane));
        view.setWebChromeClient(chrome(pane));
        view.setVisibility(View.GONE);
        activity.addContentView(view, new FrameLayout.LayoutParams(width, height));
        place(view);
        synchronized (this) {
            panes.put(tab, pane);
        }
        view.loadUrl(uri);
        show(shown);
    }

    void load(long tab, String uri) {
        Pane pane = pane(tab);
        if (pane != null) {
            pane.view.loadUrl(uri);
        }
    }

    void go(long tab, int way) {
        Pane pane = pane(tab);
        if (pane == null) {
            return;
        }
        switch (way) {
            case BACK -> pane.view.goBack();
            case FORWARD -> pane.view.goForward();
            case RELOAD -> pane.view.reload();
            case STOP -> pane.view.stopLoading();
            default -> { }
        }
    }

    /** The page drawn `percent` large, its text with it. */
    void zoom(long tab, int percent) {
        Pane pane = pane(tab);
        if (pane != null) {
            pane.view.getSettings().setTextZoom(percent);
        }
    }

    void close(long tab) {
        Pane pane;
        synchronized (this) {
            pane = panes.remove(tab);
        }
        if (pane != null) {
            ((FrameLayout) pane.view.getParent()).removeView(pane.view);
            pane.view.destroy();
        }
    }

    /** The pages placed where the page is, in the screen's pixels. */
    void place(int x, int y, int width, int height) {
        this.x = x;
        this.y = y;
        this.width = Math.max(1, width);
        this.height = Math.max(1, height);
        for (Pane pane : panes.values()) {
            place(pane.view);
        }
    }

    private void place(WebView view) {
        FrameLayout.LayoutParams layout = (FrameLayout.LayoutParams) view.getLayoutParams();
        layout.width = width;
        layout.height = height;
        layout.leftMargin = x;
        layout.topMargin = y;
        view.setLayoutParams(layout);
    }

    /** `tab`'s page shown, the others hidden; none for -1. */
    void show(long tab) {
        shown = tab;
        for (Map.Entry<Long, Pane> entry : panes.entrySet()) {
            boolean front = entry.getKey() == tab;
            entry.getValue().view.setVisibility(front ? View.VISIBLE : View.GONE);
        }
    }

    /**
     * What `tab`'s page said of itself since last asked: {address, title,
     * loading (0 or 1), progress, back (0 or 1), forward (0 or 1), app or
     * ""}; null when it said nothing new, or there is no such page.
     */
    synchronized String[] news(long tab) {
        Pane pane = panes.get(tab);
        if (pane == null || !pane.changed) {
            return null;
        }
        pane.changed = false;
        String app = pane.app == null ? "" : pane.app;
        pane.app = null;
        return new String[] {
            pane.address, pane.title, pane.loading ? "1" : "0", Integer.toString(pane.progress),
            pane.back ? "1" : "0", pane.forward ? "1" : "0", app,
        };
    }

    private synchronized Pane pane(long tab) {
        return panes.get(tab);
    }

    private WebViewClient client(Pane pane) {
        return new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                String scheme = request.getUrl().getScheme();
                if (!"http".equals(scheme) && !"https".equals(scheme)) {
                    // tel:, mailto:, an app's own: the app that opens it.
                    elsewhere(request.getUrl());
                    return true;
                }
                String path = request.getUrl().getPath();
                if (path != null && path.endsWith(".wasm")) {
                    // A Bek app: the browser runs it, in a tab of its own.
                    said(pane, () -> pane.app = request.getUrl().toString());
                    return true;
                }
                return false;
            }

            @Override
            public void onPageStarted(WebView view, String url, Bitmap icon) {
                said(pane, () -> {
                    pane.address = url;
                    pane.loading = true;
                });
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                said(pane, () -> {
                    pane.address = url;
                    pane.loading = false;
                    pane.progress = 100;
                });
            }

            @Override
            public void doUpdateVisitedHistory(WebView view, String url, boolean reload) {
                said(pane, () -> pane.address = url);
            }
        };
    }

    private void elsewhere(Uri uri) {
        try {
            activity.startActivity(new Intent(Intent.ACTION_VIEW, uri));
        } catch (ActivityNotFoundException nothing) {
            // Nothing opens it: the page stays as it is.
        }
    }

    private WebChromeClient chrome(Pane pane) {
        return new WebChromeClient() {
            @Override
            public void onReceivedTitle(WebView view, String title) {
                said(pane, () -> pane.title = title == null ? "" : title);
            }

            @Override
            public void onProgressChanged(WebView view, int progress) {
                said(pane, () -> pane.progress = progress);
            }
        };
    }

    /** What `pane`'s page said, kept for `news`; on the main thread. */
    private void said(Pane pane, Runnable change) {
        boolean back = pane.view.canGoBack();
        boolean forward = pane.view.canGoForward();
        synchronized (this) {
            change.run();
            pane.back = back;
            pane.forward = forward;
            pane.changed = true;
        }
    }
}
