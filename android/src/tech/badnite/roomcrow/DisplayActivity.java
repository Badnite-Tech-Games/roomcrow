package tech.badnite.roomcrow;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.admin.DevicePolicyManager;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Color;
import android.media.AudioManager;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.http.SslCertificate;
import android.net.http.SslError;
import android.os.Build;
import android.os.Bundle;
import android.util.Base64;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowManager;
import android.webkit.JavascriptInterface;
import android.webkit.SslErrorHandler;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import org.json.JSONObject;

import java.io.ByteArrayInputStream;
import java.security.MessageDigest;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;
import java.util.ArrayList;

public class DisplayActivity extends Activity {
    private WebView wv;
    private boolean offline, failed, asking;
    private final ArrayList<SslErrorHandler> pending = new ArrayList<>();
    private final long[] taps = new long[7];
    private int tapN;
    private ConnectivityManager cm;
    private ConnectivityManager.NetworkCallback netCb;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        if (!Cfg.has(this)) {
            startActivity(new Intent(this, SetupActivity.class));
            finish();
            return;
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        wv = new WebView(this);
        wv.setBackgroundColor(Color.BLACK);
        WebSettings s = wv.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setMediaPlaybackRequiresUserGesture(false);
        s.setSupportZoom(false);
        s.setBuiltInZoomControls(false);
        wv.addJavascriptInterface(new Bridge(), "RoomcrowNative");
        wv.setWebChromeClient(new WebChromeClient());
        wv.setWebViewClient(new Client());
        setContentView(wv);
        wv.loadUrl(Cfg.url(this));

        cm = (ConnectivityManager) getSystemService(Context.CONNECTIVITY_SERVICE);
        reload = new Runnable() {
            @Override public void run() { if (offline) load(); }
        };
        netCb = new NetCb();

        try { cm.registerDefaultNetworkCallback(netCb); } catch (Exception ignored) { netCb = null; }
    }

    private Runnable reload;

    private final class NetCb extends ConnectivityManager.NetworkCallback {
        @Override public void onAvailable(Network n) { runOnUiThread(reload); }
    }

    private void load() {
        offline = false;
        wv.loadUrl(Cfg.url(this));
    }

    @Override
    protected void onResume() {
        super.onResume();
        try {
            DevicePolicyManager d = (DevicePolicyManager) getSystemService(Context.DEVICE_POLICY_SERVICE);
            if (d.isDeviceOwnerApp(getPackageName())) startLockTask();
        } catch (Exception ignored) { }
    }

    @Override
    protected void onDestroy() {
        try { if (netCb != null) cm.unregisterNetworkCallback(netCb); } catch (Exception ignored) { }
        if (wv != null) wv.destroy();
        super.onDestroy();
    }

    @Override
    public void onWindowFocusChanged(boolean f) {
        super.onWindowFocusChanged(f);
        if (f) getWindow().getDecorView().setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
    }

    @Override
    public void onBackPressed() { /* kiosk: disabled */ }

    /** 7 taps within 5 s in the top-left 15% opens settings. */
    @Override
    public boolean dispatchTouchEvent(MotionEvent e) {
        if (e.getActionMasked() == MotionEvent.ACTION_DOWN) {
            View d = getWindow().getDecorView();
            if (e.getX() < d.getWidth() * 0.15f && e.getY() < d.getHeight() * 0.15f) {
                long now = System.currentTimeMillis();
                taps[tapN++ % 7] = now;
                if (tapN >= 7 && now - taps[tapN % 7] < 5000) {
                    tapN = 0;
                    startActivity(new Intent(this, SettingsActivity.class));
                }
            } else {
                tapN = 0;
            }
        }
        return super.dispatchTouchEvent(e);
    }

    private static String pinOf(SslCertificate c) {
        try {
            X509Certificate x;
            if (Build.VERSION.SDK_INT >= 29) {
                x = c.getX509Certificate();
            } else {
                byte[] der = SslCertificate.saveState(c).getByteArray("x509-certificate");
                x = (X509Certificate) CertificateFactory.getInstance("X.509")
                        .generateCertificate(new ByteArrayInputStream(der));
            }
            return Base64.encodeToString(
                    MessageDigest.getInstance("SHA-256").digest(x.getPublicKey().getEncoded()), Base64.NO_WRAP);
        } catch (Exception e) {
            return null;
        }
    }

    private void showOffline() {
        offline = true;
        String html = "<html><body style='background:#000;color:#ccc;font-family:sans-serif;display:flex;"
                + "align-items:center;justify-content:center;height:100vh;margin:0;text-align:center'>"
                + "<div><h1>Roomcrow</h1><p>Server unreachable. Retrying...</p><p style='color:#666'>"
                + Cfg.hostPort(this) + "</p></div><script>setTimeout(function(){location.replace("
                + JSONObject.quote(Cfg.url(this)) + ")},5000)</script></body></html>";
        wv.loadDataWithBaseURL(null, html, "text/html", "utf-8", null);
    }

    private final class Client extends WebViewClient {
        @Override
        public void onPageStarted(WebView v, String url, Bitmap f) {
            if (url.startsWith("http")) failed = false;
        }

        @Override
        public void onPageFinished(WebView v, String url) {
            if (url.startsWith("http") && !failed) offline = false;
        }

        @Override
        public void onReceivedError(WebView v, WebResourceRequest r, WebResourceError e) {
            if (r.isForMainFrame()) {
                failed = true;
                showOffline();
            }
        }

        @Override
        public void onReceivedSslError(WebView v, SslErrorHandler h, SslError err) {
            String got = pinOf(err.getCertificate());
            String stored = Cfg.pin(DisplayActivity.this);
            if (got != null && !stored.isEmpty() && got.equals(stored)) {
                h.proceed();
                return;
            }
            if (got == null || !stored.isEmpty()) { // mismatch or unreadable: never trust
                h.cancel();
                if (err.getUrl().equals(Cfg.url(DisplayActivity.this))) { failed = true; showOffline(); }
                return;
            }
            pending.add(h); // no pin yet: trust on first use
            if (asking) return;
            asking = true;
            new AlertDialog.Builder(DisplayActivity.this).setTitle("Trust this server?")
                    .setMessage("Certificate pin (SHA-256 of public key):\n\n" + got
                            + "\n\nCompare with the server's pin before trusting.")
                    .setCancelable(false)
                    .setNegativeButton("Reject", new DialogInterface.OnClickListener() {
                        @Override public void onClick(DialogInterface d, int w) { decide(null); }
                    })
                    .setPositiveButton("Trust", new DialogInterface.OnClickListener() {
                        @Override public void onClick(DialogInterface d, int w) { decide(got); }
                    }).show();
        }
    }

    private void decide(String pin) {
        if (pin != null) Cfg.setPin(this, pin);
        for (SslErrorHandler h : pending) { if (pin != null) h.proceed(); else h.cancel(); }
        pending.clear();
        asking = false;
        if (pin == null) { failed = true; showOffline(); }
    }

    private final class Bridge {
        @JavascriptInterface
        public String platform() { return "android"; }

        @JavascriptInterface
        public void command(String json) {
            try {
                JSONObject o = new JSONObject(json);
                final int arg = Math.max(0, Math.min(100, o.optInt("arg", 0)));
                String cmd = o.optString("cmd");
                if ("brightness".equals(cmd)) {
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            WindowManager.LayoutParams lp = getWindow().getAttributes();
                            lp.screenBrightness = Math.max(0.01f, arg / 100f);
                            getWindow().setAttributes(lp);
                        }
                    });
                } else if ("volume".equals(cmd)) {
                    AudioManager a = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
                    a.setStreamVolume(AudioManager.STREAM_MUSIC,
                            Math.round(a.getStreamMaxVolume(AudioManager.STREAM_MUSIC) * arg / 100f), 0);
                } // reboot: needs Device Owner, ignored
            } catch (Exception ignored) { }
        }
    }
}
