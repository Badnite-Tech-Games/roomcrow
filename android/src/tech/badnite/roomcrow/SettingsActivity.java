package tech.badnite.roomcrow;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.admin.DevicePolicyManager;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.graphics.Color;
import android.os.Bundle;
import android.provider.Settings;
import android.text.InputType;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import android.view.Gravity;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.os.Build;

public class SettingsActivity extends Activity {
    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        setContentView(new View(this));
        gate();
    }

    @Override
    protected void onResume() {
        super.onResume();
        Kiosk.lock(this);
    }

    /** Settings (server, PIN, exit) are behind the PIN; the first visit makes the user choose one. */
    private void gate() {
        final String cur = Cfg.pinCode(this);
        final EditText e = new EditText(this);
        e.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
        final AlertDialog.Builder bd = new AlertDialog.Builder(this).setView(e).setCancelable(false)
                .setNegativeButton("Cancel", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface d, int w) { finish(); }
                });
        if (cur.isEmpty()) {
            bd.setTitle("Choose a PIN (4-12 digits)").setPositiveButton("Save", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface d, int w) {
                    String s = e.getText().toString();
                    if (!s.matches("\\d{4,12}")) {
                        Toast.makeText(SettingsActivity.this, "PIN must be 4-12 digits", Toast.LENGTH_SHORT).show();
                        gate();
                        return;
                    }
                    Cfg.p(SettingsActivity.this).edit().putString("pincode", s).apply();
                    build();
                }
            });
        } else {
            bd.setTitle("Enter PIN").setPositiveButton("OK", new DialogInterface.OnClickListener() {
                @Override public void onClick(DialogInterface d, int w) {
                    if (e.getText().toString().equals(cur)) { build(); return; }
                    Toast.makeText(SettingsActivity.this, "Wrong PIN", Toast.LENGTH_SHORT).show();
                    finish();
                }
            });
        }
        bd.show();
    }

    private LinearLayout section(String title) {
        LinearLayout c = Ui.cardBox(this);
        TextView t = Ui.text(this, title, 13, Ui.ACCENT);
        t.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        c.addView(t);
        return c;
    }

    private void row(LinearLayout card, String k, String v) {
        LinearLayout r = new LinearLayout(this);
        r.addView(Ui.text(this, k, 15, Ui.MUTED), new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 4));
        TextView t = Ui.text(this, v, 15, Ui.TEXT);
        t.setGravity(Gravity.END);
        r.addView(t, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 6));
        card.addView(r, Ui.lp(this, 12));
    }

    private void build() {
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        boolean wide = getResources().getConfiguration().orientation == android.content.res.Configuration.ORIENTATION_LANDSCAPE;
        int pad = Ui.dp(this, wide ? 28 : 20);
        String ver = "?";
        try { ver = getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (Exception ignored) { }
        String ip = Ui.localIp();

        LinearLayout head = new LinearLayout(this);
        head.setGravity(Gravity.CENTER_VERTICAL);
        head.addView(Ui.logo(this, 52));
        TextView title = Ui.text(this, "Settings", 28, Ui.TEXT);
        title.setTypeface(android.graphics.Typeface.DEFAULT_BOLD);
        title.setPadding(Ui.dp(this, 16), 0, 0, 0);
        head.addView(title);

        LinearLayout server = section("SERVER");
        row(server, "Address", Cfg.has(this) ? Cfg.url(this) : "Not set");
        row(server, "Pinned certificate", Cfg.pin(this).isEmpty() ? "No" : "Yes");
        Button back = Ui.button(this, "Back to display", Ui.ACCENT);
        server.addView(back, Ui.lp(this, 18));
        back.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(SettingsActivity.this, DisplayActivity.class));
                finish();
            }
        });
        Button change = Ui.button(this, "Change server", Ui.CARD);
        server.addView(change, Ui.lp(this, 10));
        change.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(SettingsActivity.this, SetupActivity.class).putExtra("change", true));
                finish();
            }
        });

        LinearLayout info = section("DEVICE & APP");
        row(info, "App version", ver);
        row(info, "Android", Build.VERSION.RELEASE + " (SDK " + Build.VERSION.SDK_INT + ")");
        row(info, "Device", Build.MANUFACTURER + " " + Build.MODEL);
        row(info, "IP address", ip.isEmpty() ? "Unknown" : ip);

        LinearLayout sec = section("SECURITY");
        final EditText np = new EditText(this);
        np.setHint("4-12 digits");
        np.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
        sec.addView(Ui.field(this, "New PIN", np), Ui.lp(this, 12));
        Button save = Ui.button(this, "Change PIN", Ui.CARD);
        sec.addView(save, Ui.lp(this, 14));
        save.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                String s = np.getText().toString();
                if (!s.matches("\\d{4,12}")) {
                    Toast.makeText(SettingsActivity.this, "PIN must be 4-12 digits", Toast.LENGTH_SHORT).show();
                    return;
                }
                Cfg.p(SettingsActivity.this).edit().putString("pincode", s).apply();
                np.setText("");
                Toast.makeText(SettingsActivity.this, "PIN changed", Toast.LENGTH_SHORT).show();
            }
        });

        final boolean owner = Kiosk.isOwner(this);
        LinearLayout kc = section("KIOSK LOCK");
        row(kc, "Status", owner ? "Device owner: full lock" : "Screen pinning (exit with Back + Overview)");
        row(kc, "Lock enabled", Kiosk.enabled(this) ? "Yes" : "No");
        Button tog = Ui.button(this, Kiosk.enabled(this) ? "Turn lock off" : "Turn lock on", Ui.CARD);
        kc.addView(tog, Ui.lp(this, 14));
        tog.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                boolean on = !Kiosk.enabled(SettingsActivity.this);
                Kiosk.setEnabled(SettingsActivity.this, on);
                if (on) Kiosk.lock(SettingsActivity.this); else Kiosk.unlock(SettingsActivity.this);
                build();
            }
        });
        if (owner) {
            Button rm = Ui.button(this, "Remove device-owner lock", Ui.DANGER);
            kc.addView(rm, Ui.lp(this, 10));
            rm.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    new AlertDialog.Builder(SettingsActivity.this).setTitle("Remove device-owner lock?")
                            .setMessage("The device is released from kiosk mode.")
                            .setNegativeButton("Cancel", null)
                            .setPositiveButton("Remove", new DialogInterface.OnClickListener() {
                                @Override public void onClick(DialogInterface d, int w) {
                                    Toast.makeText(SettingsActivity.this, Kiosk.removeOwner(SettingsActivity.this)
                                            ? "Lock removed" : "Could not remove the lock", Toast.LENGTH_SHORT).show();
                                    build();
                                }
                            }).show();
                }
            });
        } else {
            kc.addView(Ui.text(this, "Full lock (no pin prompt, no escape gestures): on a freshly reset device with no accounts run\nadb shell dpm set-device-owner tech.badnite.roomcrow/.AdminReceiver", 13, Ui.MUTED), Ui.lp(this, 12));
        }

        LinearLayout ex = section("EXIT");
        ex.addView(Ui.text(this, "Leaves kiosk mode and opens the Home app chooser.", 14, Ui.MUTED), Ui.lp(this, 8));
        Button exit = Ui.button(this, "Exit kiosk (PIN)", Ui.DANGER);
        ex.addView(exit, Ui.lp(this, 14));
        exit.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { askPin(); }
        });

        LinearLayout col = new LinearLayout(this);
        col.setOrientation(LinearLayout.VERTICAL);
        col.addView(head);
        if (wide) {
            LinearLayout two = new LinearLayout(this);
            LinearLayout l = new LinearLayout(this), r = new LinearLayout(this);
            l.setOrientation(LinearLayout.VERTICAL);
            r.setOrientation(LinearLayout.VERTICAL);
            l.addView(server);
            l.addView(kc, Ui.lp(this, 14));
            l.addView(ex, Ui.lp(this, 14));
            r.addView(info);
            r.addView(sec, Ui.lp(this, 14));
            two.addView(l, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
            LinearLayout.LayoutParams rp = new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1);
            rp.leftMargin = Ui.dp(this, 14);
            two.addView(r, rp);
            col.addView(two, Ui.lp(this, 18));
        } else {
            col.addView(server, Ui.lp(this, 18));
            col.addView(info, Ui.lp(this, 14));
            col.addView(sec, Ui.lp(this, 14));
            col.addView(kc, Ui.lp(this, 14));
            col.addView(ex, Ui.lp(this, 14));
        }
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Ui.BG);
        sv.setPadding(pad, pad, pad, pad);
        sv.addView(col);
        Ui.fit(sv);
        setContentView(sv);
    }

    private void askPin() {
        final EditText e = new EditText(this);
        e.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
        new AlertDialog.Builder(this).setTitle("Enter PIN").setView(e)
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Exit", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface d, int w) {
                        if (!e.getText().toString().equals(Cfg.pinCode(SettingsActivity.this))) {
                            Toast.makeText(SettingsActivity.this, "Wrong PIN", Toast.LENGTH_SHORT).show();
                            return;
                        }
                        exitKiosk();
                    }
                }).show();
    }

    private void exitKiosk() {
        Kiosk.unlock(this);
        try { startActivity(new Intent(Settings.ACTION_HOME_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); }
        catch (Exception ignored) { }
        finishAffinity();
    }
}
