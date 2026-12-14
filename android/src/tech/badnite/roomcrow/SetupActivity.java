package tech.badnite.roomcrow;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.graphics.Color;
import android.net.nsd.NsdManager;
import android.net.nsd.NsdServiceInfo;
import android.net.wifi.WifiManager;
import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.net.InetAddress;
import java.util.ArrayDeque;
import java.util.HashSet;
import java.util.Map;

public class SetupActivity extends Activity {
    private static final String TYPE = "_roomcrow._tcp";

    private NsdManager nsd;
    private NsdManager.DiscoveryListener discovery;
    private WifiManager.MulticastLock lock;
    private LinearLayout list;
    private TextView status;
    private final ArrayDeque<NsdServiceInfo> queue = new ArrayDeque<>();
    private final HashSet<String> seen = new HashSet<>();
    private boolean resolving;

    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        if (Cfg.has(this) && !getIntent().getBooleanExtra("change", false)) {
            goDisplay();
            return;
        }
        build();
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        setIntent(i);
        if (Cfg.has(this) && !i.getBooleanExtra("change", false)) goDisplay();
    }

    private void goDisplay() {
        startActivity(new Intent(this, DisplayActivity.class));
        finish();
    }

    private void build() {
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Ui.BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = Ui.dp(this, 24);
        root.setPadding(pad, pad, pad, pad);
        sv.addView(root);

        root.addView(Ui.text(this, "Roomcrow Screen", 28, Color.WHITE));
        status = Ui.text(this, "Searching for servers on the network...", 15, Color.GRAY);
        root.addView(status, Ui.lp(this, 6));
        list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        root.addView(list, Ui.lp(this, 12));

        root.addView(Ui.text(this, "Or enter the address manually", 16, Color.LTGRAY), Ui.lp(this, 28));
        final EditText et = new EditText(this);
        et.setHint("192.168.1.10  or  host:8787  or  https://...");
        et.setHintTextColor(Color.GRAY);
        et.setTextColor(Color.WHITE);
        et.setSingleLine(true);
        et.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        et.setTextSize(18);
        root.addView(et, Ui.lp(this, 6));
        Button go = Ui.button(this, "Connect", Ui.ACCENT);
        root.addView(go, Ui.lp(this, 12));
        go.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (Cfg.saveManual(SetupActivity.this, et.getText().toString())) goDisplay();
                else Toast.makeText(SetupActivity.this, "Invalid address", Toast.LENGTH_SHORT).show();
            }
        });
        if (Cfg.has(this)) et.setText(Cfg.hostPort(this));
        setContentView(sv);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (list != null) startDiscovery();
    }

    @Override
    protected void onPause() {
        super.onPause();
        stopDiscovery();
    }

    private void startDiscovery() {
        if (discovery != null) return;
        try {
            WifiManager wm = (WifiManager) getApplicationContext().getSystemService(Context.WIFI_SERVICE);
            lock = wm.createMulticastLock("roomcrow");
            lock.setReferenceCounted(false);
            lock.acquire();
            nsd = (NsdManager) getSystemService(Context.NSD_SERVICE);
            discovery = new NsdManager.DiscoveryListener() {
                @Override public void onStartDiscoveryFailed(String t, int e) { discovery = null; }
                @Override public void onStopDiscoveryFailed(String t, int e) { }
                @Override public void onDiscoveryStarted(String t) { }
                @Override public void onDiscoveryStopped(String t) { }
                @Override public void onServiceLost(NsdServiceInfo s) { }

                @Override
                public void onServiceFound(NsdServiceInfo s) {
                    synchronized (queue) {
                        if (!seen.add(s.getServiceName())) return;
                        queue.add(s);
                    }
                    next();
                }
            };
            nsd.discoverServices(TYPE, NsdManager.PROTOCOL_DNS_SD, discovery);
        } catch (Exception e) {
            discovery = null;
            status.setText("Discovery unavailable. Enter the address manually.");
        }
    }

    private void stopDiscovery() {
        try { if (nsd != null && discovery != null) nsd.stopServiceDiscovery(discovery); } catch (Exception ignored) { }
        discovery = null;
        try { if (lock != null && lock.isHeld()) lock.release(); } catch (Exception ignored) { }
        synchronized (queue) { queue.clear(); seen.clear(); resolving = false; }
    }

    /** NsdManager resolves one service at a time on API 24. */
    private void next() {
        final NsdServiceInfo s;
        synchronized (queue) {
            if (resolving || queue.isEmpty()) return;
            s = queue.poll();
            resolving = true;
        }
        try {
            nsd.resolveService(s, new NsdManager.ResolveListener() {
                @Override
                public void onResolveFailed(NsdServiceInfo i, int e) {
                    done();
                }

                @Override
                public void onServiceResolved(NsdServiceInfo i) {
                    add(i);
                    done();
                }
            });
        } catch (Exception e) {
            done();
        }
    }

    private void done() {
        synchronized (queue) { resolving = false; }
        next();
    }

    private static String txt(Map<String, byte[]> m, String k) {
        byte[] v = m == null ? null : m.get(k);
        return v == null ? "" : new String(v);
    }

    private void add(final NsdServiceInfo i) {
        InetAddress a = i.getHost();
        if (a == null) return;
        final String host = a.getHostAddress().split("%")[0];
        final int port = i.getPort();
        // Announcements are unauthenticated: accept only a plain path, always use TLS, and take no
        // pin from them. The user confirms the certificate fingerprint on first connect.
        String advertised = txt(i.getAttributes(), "path");
        final String path = advertised.matches("/[A-Za-z0-9/_.-]*") && !advertised.contains("..") ? advertised : "/display";
        final boolean tls = true;
        final String pin = "";
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (isFinishing()) return;
                status.setText("Tap a server to connect");
                TextView row = Ui.text(SetupActivity.this,
                        i.getServiceName() + "\n" + host + ":" + port + (tls ? "  (TLS)" : ""), 20, Color.WHITE);
                int p = Ui.dp(SetupActivity.this, 18);
                row.setPadding(p, p, p, p);
                row.setBackground(Ui.round(SetupActivity.this, Ui.CARD));
                row.setOnClickListener(new View.OnClickListener() {
                    @Override
                    public void onClick(View v) {
                        Cfg.save(SetupActivity.this, host, port, tls, pin, path);
                        goDisplay();
                    }
                });
                list.addView(row, Ui.lp(SetupActivity.this, 10));
            }
        });
    }
}
