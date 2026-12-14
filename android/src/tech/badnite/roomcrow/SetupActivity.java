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
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import java.net.InetAddress;
import java.util.ArrayDeque;
import java.util.ArrayList;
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
    private final HashSet<String> shown = new HashSet<>();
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

    private static final class Found {
        String name, host, path; int port;
    }
    private final ArrayList<Found> found = new ArrayList<>();
    private String typed = "";
    private TextView foundLbl;

    @Override
    public void onConfigurationChanged(android.content.res.Configuration c) {
        super.onConfigurationChanged(c);
        if (list != null) { build(); for (Found f : found) card(f); }
    }

    private void build() {
        getWindow().addFlags(android.view.WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        boolean wide = getResources().getConfiguration().orientation == android.content.res.Configuration.ORIENTATION_LANDSCAPE;
        int pad = Ui.dp(this, wide ? 28 : 22);

        // header: logo, title, subtitle, searching indicator
        LinearLayout head = new LinearLayout(this);
        head.setOrientation(LinearLayout.VERTICAL);
        head.addView(Ui.logo(this, wide ? 84 : 72));
        head.addView(Ui.text(this, "Roomcrow Screen", 30, Ui.TEXT), Ui.lp(this, 16));
        ((TextView) head.getChildAt(1)).setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        head.addView(Ui.text(this, "Connect this display to your Roomcrow server.", 16, Ui.MUTED), Ui.lp(this, 6));
        LinearLayout srch = new LinearLayout(this);
        srch.setGravity(android.view.Gravity.CENTER_VERTICAL);
        srch.addView(Ui.dots(this));
        status = Ui.text(this, "Searching for servers on the network\u2026", 14, Ui.MUTED);
        srch.addView(status);
        head.addView(srch, Ui.lp(this, 20));

        // body: discovered servers + manual entry
        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        foundLbl = Ui.text(this, "Servers found", 13, Ui.MUTED);
        foundLbl.setVisibility(found.isEmpty() ? View.GONE : View.VISIBLE);
        body.addView(foundLbl);
        list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        body.addView(list, Ui.lp(this, 8));

        LinearLayout manual = Ui.cardBox(this);
        manual.addView(Ui.text(this, "Enter address manually", 18, Ui.TEXT));
        ((TextView) manual.getChildAt(0)).setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        final EditText et = new EditText(this);
        et.setHint("192.168.1.10  or  host:8787  or  https://...");
        et.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        manual.addView(Ui.field(this, "Server address", et), Ui.lp(this, 12));
        Button go = Ui.button(this, "Connect", Ui.ACCENT);
        manual.addView(go, Ui.lp(this, 14));
        body.addView(manual, Ui.lp(this, 20));
        go.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                if (Cfg.saveManual(SetupActivity.this, et.getText().toString())) goDisplay();
                else Toast.makeText(SetupActivity.this, "Invalid address", Toast.LENGTH_SHORT).show();
            }
        });
        et.addTextChangedListener(new android.text.TextWatcher() {
            @Override public void beforeTextChanged(CharSequence a, int b, int c, int d) { }
            @Override public void onTextChanged(CharSequence a, int b, int c, int d) { typed = a.toString(); }
            @Override public void afterTextChanged(android.text.Editable e) { }
        });
        et.setText(typed.isEmpty() && Cfg.has(this) ? Cfg.hostPort(this) : typed);

        LinearLayout root = new LinearLayout(this);
        root.setBackgroundColor(Ui.BG);
        root.setPadding(pad, pad, pad, pad);
        ScrollView bs = new ScrollView(this);
        bs.setVerticalScrollBarEnabled(false);
        if (wide) {
            bs.addView(body);
            root.setOrientation(LinearLayout.HORIZONTAL);
            head.setGravity(android.view.Gravity.CENTER_VERTICAL);
            root.addView(head, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 4));
            bs.setPadding(pad, 0, 0, 0);
            root.addView(bs, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 5));
            Ui.fit(root);
            setContentView(root);
        } else {
            root.setOrientation(LinearLayout.VERTICAL);
            LinearLayout col = new LinearLayout(this);
            col.setOrientation(LinearLayout.VERTICAL);
            col.addView(head);
            body.setPadding(0, Ui.dp(this, 24), 0, 0);
            col.addView(body);
            bs.addView(col);
            root.addView(bs, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
            Ui.fit(root);
            setContentView(root);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        Kiosk.lock(this);
        if (list != null) startDiscovery();
    }

    @Override
    protected void onPause() {
        super.onPause();
        stopDiscovery();
    }

    private void startDiscovery() {
        if (discovery != null) return;
        list.removeAllViews();
        shown.clear();
        found.clear();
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
                if (isFinishing() || !shown.add(host + ":" + port)) return; // one row per server
                Found f = new Found();
                f.name = i.getServiceName(); f.host = host; f.port = port; f.path = path;
                found.add(f);
                card(f);
            }
        });
    }

    private void card(final Found f) {
        status.setText("Tap a server to connect");
        foundLbl.setVisibility(View.VISIBLE);
        LinearLayout row = new LinearLayout(this);
        row.setGravity(android.view.Gravity.CENTER_VERTICAL);
        int p = Ui.dp(this, 18);
        row.setPadding(p, p, p, p);
        row.setMinimumHeight(Ui.dp(this, 76));
        row.setBackground(Ui.card(this, true));
        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        TextView n = Ui.text(this, f.name, 19, Ui.TEXT);
        n.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        col.addView(n);
        col.addView(Ui.text(this, f.host + ":" + f.port, 14, Ui.MUTED), Ui.lp(this, 2));
        row.addView(col, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        row.addView(Ui.chip(this, "Secure", Ui.GOOD)); // discovered servers always use TLS
        TextView ch = Ui.text(this, "\u203A", 30, Ui.MUTED);
        ch.setPadding(Ui.dp(this, 12), 0, 0, 0);
        row.addView(ch);
        row.setOnClickListener(new View.OnClickListener() {
            @Override
            public void onClick(View v) {
                Cfg.save(SetupActivity.this, f.host, f.port, true, "", f.path);
                goDisplay();
            }
        });
        list.addView(row, Ui.lp(this, 10));
    }
}
