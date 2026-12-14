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
import android.widget.Toast;

public class SettingsActivity extends Activity {
    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        setContentView(new View(this));
        gate();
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

    private void build() {
        ScrollView sv = new ScrollView(this);
        sv.setBackgroundColor(Ui.BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = Ui.dp(this, 24);
        root.setPadding(pad, pad, pad, pad);
        sv.addView(root);

        root.addView(Ui.text(this, "Settings", 28, Color.WHITE));
        String ver = "?";
        try { ver = getPackageManager().getPackageInfo(getPackageName(), 0).versionName; } catch (Exception ignored) { }
        root.addView(Ui.text(this, "Server: " + (Cfg.has(this) ? Cfg.url(this) : "not set")
                + "\nPinned certificate: " + (Cfg.pin(this).isEmpty() ? "no" : "yes")
                + "\nVersion: " + ver, 16, Color.LTGRAY), Ui.lp(this, 10));

        Button back = Ui.button(this, "Back to display", Ui.ACCENT);
        root.addView(back, Ui.lp(this, 24));
        back.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(SettingsActivity.this, DisplayActivity.class));
                finish();
            }
        });

        Button change = Ui.button(this, "Change server", Ui.CARD);
        root.addView(change, Ui.lp(this, 12));
        change.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(SettingsActivity.this, SetupActivity.class).putExtra("change", true));
                finish();
            }
        });

        root.addView(Ui.text(this, "Exit PIN", 16, Color.LTGRAY), Ui.lp(this, 28));
        final EditText np = new EditText(this);
        np.setHint("New PIN (4-12 digits)");
        np.setHintTextColor(Color.GRAY);
        np.setTextColor(Color.WHITE);
        np.setInputType(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD);
        root.addView(np, Ui.lp(this, 4));
        Button save = Ui.button(this, "Change PIN", Ui.CARD);
        root.addView(save, Ui.lp(this, 8));
        save.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                String s = np.getText().toString();
                if (s.length() < 4 || s.length() > 12) {
                    Toast.makeText(SettingsActivity.this, "PIN must be 4-12 digits", Toast.LENGTH_SHORT).show();
                    return;
                }
                Cfg.p(SettingsActivity.this).edit().putString("pincode", s).apply();
                np.setText("");
                Toast.makeText(SettingsActivity.this, "PIN changed", Toast.LENGTH_SHORT).show();
            }
        });

        Button exit = Ui.button(this, "Exit kiosk (PIN)", Color.rgb(160, 50, 50));
        root.addView(exit, Ui.lp(this, 32));
        exit.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { askPin(); }
        });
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
        try { stopLockTask(); } catch (Exception ignored) { }
        try { startActivity(new Intent(Settings.ACTION_HOME_SETTINGS).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); }
        catch (Exception ignored) { }
        finishAffinity();
    }
}
