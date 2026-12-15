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
        // Draw under the camera cutout (notch); the page keeps its text inside the safe area.
        if (Build.VERSION.SDK_INT >= 28) {
            getWindow().getAttributes().layoutInDisplayCutoutMode = Build.VERSION.SDK_INT >= 30
                    ? WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS
                    : WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        }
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
        Kiosk.lock(this);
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
        if (f) Kiosk.lock(this);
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

    /** Company name and logo remembered from the last online visit; Roomcrow's own mark until then. */
    private String brandHtml() {
        String name = Cfg.p(this).getString("brand_name", "");
        String logo = Cfg.p(this).getString("brand_logo", "");
        String mark = "<svg viewBox='0 0 48 48' fill='none' stroke='#F0F3F8' stroke-width='3.5' stroke-linecap='round' stroke-linejoin='round'>"
                + "<path d='M13 42V22a11 11 0 0 1 22 0v20z'/><path d='M20 32h8'/></svg>";
        String box = logo.matches("data:image/(png|jpeg|webp|svg\\+xml);base64,[A-Za-z0-9+/=]+")
                ? "<div class='logo' style='background:#fff;width:auto;min-width:84px;padding:0 18px'><img src='" + logo + "' style='max-height:56px;max-width:220px'></div>"
                : "<div class='logo'>" + mark + "</div>";
        return box + (name.isEmpty() ? "" : "<div style='font-size:20px;font-weight:600;margin:-6px 0 18px'>" + android.text.Html.escapeHtml(name) + "</div>");
    }

    private void showOffline() {
        offline = true;
        String html = "<!doctype html><html><head><meta name='viewport' content='width=device-width,initial-scale=1'><style>"
                + "html,body{margin:0;height:100%;background:#0F1218;color:#F0F3F8;font-family:sans-serif}"
                + "body{display:flex;align-items:center;justify-content:center;text-align:center}"
                + ".c{padding:32px;max-width:520px}"
                + ".logo{width:84px;height:84px;border-radius:22px;background:#1E2530;border:1px solid #2E3746;margin:0 auto 24px;"
                + "display:flex;align-items:center;justify-content:center}"
                + ".logo svg{width:48px;height:48px}"
                + "h1{font-size:28px;margin:0 0 10px}"
                + ".a{display:inline-block;color:#8A95A6;background:#1E2530;border:1px solid #2E3746;border-radius:20px;padding:6px 16px;font-size:15px}"
                + ".r{margin-top:24px;color:#8A95A6;font-size:16px}"
                + ".d span{display:inline-block;width:9px;height:9px;margin:0 4px;border-radius:50%;background:#4D9EFF;opacity:.25;animation:p 1.2s infinite}"
                + ".d span:nth-child(2){animation-delay:.2s}.d span:nth-child(3){animation-delay:.4s}"
                + "@keyframes p{50%{opacity:1}}</style></head><body><div class='c'>"
                + brandHtml()
                + "<h1>Cannot reach the server</h1><div class='a'>" + android.text.Html.escapeHtml(Cfg.hostPort(this)) + "</div>"
                + "<div class='r'><span id='t'>Retrying in 5 s</span></div><div class='d' style='margin-top:18px'><span></span><span></span><span></span></div>"
                + "<script>var n=5,e=document.getElementById('t'),u=" + JSONObject.quote(Cfg.url(this)).replace("<", "\\u003c")
                + ";setInterval(function(){n--;if(n<=0){e.textContent='Retrying\u2026';location.replace(u)}else e.textContent='Retrying in '+n+' s'},1000)</script>"
                + "</div></body></html>";
        wv.loadDataWithBaseURL(null, html, "text/html", "utf-8", null);
    }

    private final class Client extends WebViewClient {
        @Override
        public void onPageStarted(WebView v, String url, Bitmap f) {
            if (url.startsWith("http")) failed = false;
        }

        @Override
        public void onPageFinished(WebView v, String url) {
            if (url.startsWith("http") && !failed) {
                offline = false;
                injectInsets();
                // Remember the company name and logo so the offline page can show them.
                v.evaluateJavascript("(async function(){try{var i=await (await fetch('/api/info')).json(),d='';"
                        + "if(i.logo){var b=await (await fetch('/api/branding/logo?v='+i.logo)).blob();"
                        + "d=await new Promise(function(r){var f=new FileReader();f.onload=function(){r(f.result)};f.readAsDataURL(b)})}"
                        + "RoomcrowNative.brand(i.company||'',d)}catch(e){}})()", null);
            }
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
                    .setMessage("Certificate fingerprint (SHA-256 of the public key):\n\n" + got
                            + "\n\nCompare it with the fingerprint on the server's Settings page before trusting it.")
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

    /** The page cannot see the camera cutout on every WebView: hand it the safe insets as CSS variables. */
    private void injectInsets() {
        if (Build.VERSION.SDK_INT < 28 || wv == null) return;
        android.view.WindowInsets wi = getWindow().getDecorView().getRootWindowInsets();
        android.view.DisplayCutout dc = wi == null ? null : wi.getDisplayCutout();
        float d = getResources().getDisplayMetrics().density;
        int l = dc == null ? 0 : dc.getSafeInsetLeft(), r = dc == null ? 0 : dc.getSafeInsetRight();
        int t = dc == null ? 0 : dc.getSafeInsetTop(), b = dc == null ? 0 : dc.getSafeInsetBottom();
        wv.evaluateJavascript("var s=document.documentElement.style;s.setProperty('--native-sl','" + Math.round(l / d) + "px');"
                + "s.setProperty('--native-sr','" + Math.round(r / d) + "px');s.setProperty('--native-st','" + Math.round(t / d) + "px');"
                + "s.setProperty('--native-sb','" + Math.round(b / d) + "px')", null);
    }

    @Override
    public void onConfigurationChanged(android.content.res.Configuration c) {
        super.onConfigurationChanged(c);
        if (wv != null) wv.post(new Runnable() { @Override public void run() { injectInsets(); } });
    }

    /** Draws the WebView into a JPEG (max 1280 px wide) and lets the page upload it with its own token. */
    private void screenshot() {
        if (wv == null || wv.getWidth() == 0) return;
        try {
            float k = Math.min(1f, 1280f / wv.getWidth());
            Bitmap bm = Bitmap.createBitmap(Math.round(wv.getWidth() * k), Math.round(wv.getHeight() * k), Bitmap.Config.RGB_565);
            android.graphics.Canvas cv = new android.graphics.Canvas(bm);
            cv.scale(k, k);
            wv.draw(cv);
            java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
            bm.compress(Bitmap.CompressFormat.JPEG, 70, out);
            bm.recycle();
            String b64 = Base64.encodeToString(out.toByteArray(), Base64.NO_WRAP);
            wv.evaluateJavascript("(function(){var s=atob('" + b64 + "'),a=new Uint8Array(s.length);for(var i=0;i<s.length;i++)a[i]=s.charCodeAt(i);"
                    + "fetch('/api/display/screenshot',{method:'POST',headers:{'Authorization':'Bearer '+localStorage.getItem('rc_device_token'),'Content-Type':'image/jpeg'},body:a})})()", null);
        } catch (Throwable ignored) { }
    }

    private final class Bridge {
        @JavascriptInterface
        public void brand(String company, String logo) {
            if (company == null) company = "";
            if (logo == null || logo.length() > 900_000 || !logo.matches("data:image/(png|jpeg|webp|svg\\+xml);base64,[A-Za-z0-9+/=]+")) logo = "";
            Cfg.p(DisplayActivity.this).edit().putString("brand_name", company.length() > 80 ? company.substring(0, 80) : company)
                    .putString("brand_logo", logo).apply();
        }

        @JavascriptInterface
        public String platform() { return "android"; }

        /** {"salt","hash","default"} from the door state: the panel's kiosk PIN, checked offline in Settings. */
        @JavascriptInterface
        public void kioskPin(String json) {
            try {
                JSONObject o = new JSONObject(json);
                String salt = o.optString("salt"), hash = o.optString("hash");
                if (salt.length() <= 64 && hash.matches("[0-9a-f]{64}"))
                    Cfg.setKioskPin(DisplayActivity.this, salt, hash, o.optBoolean("default", false));
            } catch (Exception ignored) { }
        }

        @JavascriptInterface
        public String info() {
            try {
                String v = "";
                try { v = getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (Exception ignored) { }
                return new JSONObject().put("os", "Android " + Build.VERSION.RELEASE)
                        .put("model", Build.MANUFACTURER + " " + Build.MODEL).put("app", v)
                        .put("ip", Ui.localIp()).toString();
            } catch (Exception e) { return "{}"; }
        }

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
                } else if ("mute".equals(cmd)) {
                    AudioManager a = (AudioManager) getSystemService(Context.AUDIO_SERVICE);
                    a.adjustStreamVolume(AudioManager.STREAM_MUSIC, o.optBoolean("arg", true) ? AudioManager.ADJUST_MUTE : AudioManager.ADJUST_UNMUTE, 0);
                } else if ("reboot".equals(cmd)) {
                    // Only a Device Owner may reboot; otherwise the command is ignored.
                    if (Kiosk.isOwner(DisplayActivity.this)) {
                        try {
                            ((DevicePolicyManager) getSystemService(Context.DEVICE_POLICY_SERVICE))
                                    .reboot(new android.content.ComponentName(DisplayActivity.this, AdminReceiver.class));
                        } catch (Exception ignored) { }
                    }
                } else if ("restart_app".equals(cmd)) {
                    runOnUiThread(new Runnable() { @Override public void run() { recreate(); } });
                } else if ("exit_kiosk".equals(cmd)) {
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            Kiosk.unlock(DisplayActivity.this);
                            try { startActivity(new Intent(android.provider.Settings.ACTION_HOME_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); }
                            catch (Exception ignored) { }
                            finishAffinity();
                        }
                    });
                } else if ("screenshot".equals(cmd)) {
                    runOnUiThread(new Runnable() { @Override public void run() { screenshot(); } });
                }
            } catch (Exception ignored) { }
        }
    }
}
