package io.github.bek_family.browser;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.DownloadManager;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.view.View;
import android.webkit.CookieManager;
import android.webkit.URLUtil;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.Toast;

import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The web's pages, one WebView a tab, over the page's place on the screen:
 * the one of the tab in front shown, the others kept behind it, as the
 * desktop's stack keeps WebKitGTK's. The native side asks what each page
 * says of itself (its address, title, how far it loaded, where it can go)
 * rather than being told: it asks while a page is in front. A file a page
 * downloads goes to the phone's Downloads, through the system's download
 * manager, which tells of it in a notification. Every method but `news`
 * runs on the main thread, as a WebView's must.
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
        /** The addresses downloads came from, as asked and as answered: no page's. */
        final Set<String> downloads = new HashSet<>();
        boolean changed = true;

        Pane(WebView view) {
            this.view = view;
        }
    }

    /** `filename*=UTF-8''name` or `filename="name"` in a Content-Disposition. */
    private static final Pattern FILENAME = Pattern.compile(
        "filename\\*?\\s*=\\s*(?:UTF-8'')?\"?([^\";]+)\"?", Pattern.CASE_INSENSITIVE);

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
        view.setDownloadListener((url, agent, disposition, mime, length) -> {
            // The page stays: its address said again, for the tab sent to
            // the download's to come back to it. A tab that showed no page
            // (its WebView then names the address asked for) is blank, as
            // WebKit leaves it — else, restored, it would download again.
            String shown = view.getUrl();
            boolean none = view.copyBackForwardList().getCurrentItem() == null;
            said(pane, () -> {
                pane.downloads.add(url);
                if (shown != null && none) {
                    pane.downloads.add(shown);
                }
                pane.address = none || shown == null ? "about:blank" : shown;
            });
            download(url, agent, disposition, mime);
        });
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
                    address(pane, url);
                    pane.loading = true;
                });
            }

            @Override
            public void onPageFinished(WebView view, String url) {
                said(pane, () -> {
                    address(pane, url);
                    pane.loading = false;
                    pane.progress = 100;
                });
            }

            @Override
            public void doUpdateVisitedHistory(WebView view, String url, boolean reload) {
                said(pane, () -> address(pane, url));
            }
        };
    }

    /** The file at `url` downloaded to Downloads, with the page's cookies. */
    private void download(String url, String agent, String disposition, String mime) {
        Uri uri = Uri.parse(url);
        String scheme = uri.getScheme();
        if (!"http".equals(scheme) && !"https".equals(scheme)) {
            Toast.makeText(activity, R.string.cannot_download, Toast.LENGTH_SHORT).show();
            return;
        }
        String name = nameOf(url, disposition, mime);
        DownloadManager.Request request = new DownloadManager.Request(uri)
            .addRequestHeader("User-Agent", agent)
            .setTitle(name)
            .setNotificationVisibility(
                DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
        if (mime != null && !mime.isEmpty()) {
            request.setMimeType(mime);
        }
        String cookies = CookieManager.getInstance().getCookie(url);
        if (cookies != null) {
            request.addRequestHeader("Cookie", cookies);
        }
        if (Build.VERSION.SDK_INT >= 29) {
            request.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name);
        } else {
            // Android 9 lets an app write there only with a permission
            // asked at run time: its own Downloads instead.
            request.setDestinationInExternalFilesDir(activity, Environment.DIRECTORY_DOWNLOADS, name);
        }
        activity.getSystemService(DownloadManager.class).enqueue(request);
        String said = activity.getString(R.string.downloading, name);
        Toast.makeText(activity, said, Toast.LENGTH_SHORT).show();
    }

    /**
     * The name a download is saved under: the one its server gives
     * (`Content-Disposition`'s `filename`), else one made of its address
     * and type, as the system makes it — which adds ".bin" to a name with
     * no ending.
     */
    static String nameOf(String url, String disposition, String mime) {
        if (disposition != null) {
            Matcher given = FILENAME.matcher(disposition);
            if (given.find()) {
                String name = Uri.decode(given.group(1)).trim();
                int slash = name.lastIndexOf('/');
                name = name.substring(slash + 1);
                if (!name.isEmpty() && !name.startsWith(".")) {
                    return name;
                }
            }
        }
        return URLUtil.guessFileName(url, disposition, mime);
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

    /** `pane`'s page now at `url`, unless that is a download's, which is no page. */
    private static void address(Pane pane, String url) {
        if (url != null && !pane.downloads.contains(url)) {
            pane.address = url;
        }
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
