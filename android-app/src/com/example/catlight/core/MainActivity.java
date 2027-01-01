package com.example.catlight.core;

import android.app.Activity;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Color;
import android.graphics.LinearGradient;
import android.graphics.Matrix;
import android.graphics.Outline;
import android.graphics.Shader;
import android.graphics.drawable.GradientDrawable;
import android.hardware.Camera;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.provider.MediaStore;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewOutlineProvider;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.FrameLayout;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.SeekBar;
import android.widget.TextView;
import android.widget.Toast;

import java.io.OutputStream;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/**
 * Clean-room 补光相机 App：UI 与相机由 Android 原生层负责，
 * 色板/渐变/亮度/延时连拍/画幅全部通过 JNI 调用 Rust 核心 catlight_core。
 */
public class MainActivity extends Activity {
    private static final int REQ_CAMERA = 1001;
    private static final String[] RATIO_LABELS = {"1:1", "4:3", "16:9", "全屏"};
    // TODO: 换成你自己的仓库地址；更新清单放 {"latest":"x.y.z","apk":"https://..."}
    private static final String GITHUB_URL = "https://github.com/G291131988/catlight";
    /** 更新清单多源回退：Release 固定 URL 发版即生效；raw/jsDelivr 兜底（jsDelivr 对分支有最长 12h 缓存）。 */
    private static final String[] UPDATE_URLS = {
            "https://github.com/G291131988/catlight/releases/latest/download/latest.json",
            "https://raw.githubusercontent.com/G291131988/catlight/main/latest.json",
            "https://cdn.jsdelivr.net/gh/G291131988/catlight@main/latest.json",
            "https://fastly.jsdelivr.net/gh/G291131988/catlight@main/latest.json",
    };

    private final CatLightBridge core = CatLightBridge.INSTANCE;

    private SharedPreferences sp;
    private LightView lightView;
    private SurfaceView previewView;
    private FrameLayout cameraCard;
    private TextView countdownText;
    private LinearLayout controls;
    private HorizontalScrollView origScroll;
    private LinearLayout origRow;
    private LinearLayout buttonRow;
    private SeekBar brightnessBar;
    private TextView brightnessLabel;
    private Button shutterBtn;
    private final List<View> tintTargets = new ArrayList<>();

    private int modeCode = 0;          // 0=全屏 1=上下渐变 2=上下硬分屏
    private int topRgb = 0xFFF8F0;
    private int bottomRgb = 0xE8F2FF;
    private int brightness = 80;
    private int delaySecs = 0;         // 0/3/5/8
    private int burstCount = 1;        // 1/3
    private int ratioCode = 2;         // 1..4
    private boolean hd = false;
    private boolean sound = true;
    private int cameraId = 1;          // 1=前摄 0=后摄
    private final ArrayList<Integer> favorites = new ArrayList<>();

    private Camera camera;
    private boolean previewReady = false;
    private boolean previewActive = false; // Camera1 takePicture 前必须处于预览态
    private int camGen = 0;            // 相机代次：切摄/释放后让旧回调与旧重试全部失效
    private int capFacing = 0;         // 拍摄瞬间的朝向快照（回调解码时用，避免切摄后错用）
    private int capOrientation = 90;
    private final Camera.CameraInfo cameraInfo = new Camera.CameraInfo();
    private long shutterHandle = 0;
    private long lastTickMs = 0;
    private long captureStartMs = 0;
    private final Handler handler = new Handler(Looper.getMainLooper());

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_PORTRAIT);
        getWindow().setFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN,
                WindowManager.LayoutParams.FLAG_FULLSCREEN);
        sp = getSharedPreferences("catlight_core", MODE_PRIVATE);
        loadState();

        FrameLayout root = new FrameLayout(this);
        lightView = new LightView(this);
        root.addView(lightView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        cameraCard = new FrameLayout(this);
        // 原版 ZoomManager 默认宽度 = screenWidth/4 + 缩放默认(max/2) = 屏宽一半
        int cardW = getResources().getDisplayMetrics().widthPixels / 2;
        int cardH = core.ratioHeight(ratioCode, cardW,
                getResources().getDisplayMetrics().widthPixels,
                getResources().getDisplayMetrics().heightPixels);
        FrameLayout.LayoutParams cardLp = new FrameLayout.LayoutParams(cardW, cardH);
        cardLp.gravity = Gravity.TOP | Gravity.CENTER_HORIZONTAL;
        cardLp.topMargin = dp(88);
        root.addView(cameraCard, cardLp);
        roundCardCorners(cameraCard, dp(20));
        enableCardDrag(cameraCard);

        previewView = new SurfaceView(this);
        cameraCard.addView(previewView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        previewView.getHolder().addCallback(new SurfaceHolder.Callback() {
            @Override public void surfaceCreated(SurfaceHolder holder) { previewReady = true; startPreview(); }
            @Override public void surfaceChanged(SurfaceHolder holder, int f, int w, int h) { startPreview(); }
            @Override public void surfaceDestroyed(SurfaceHolder holder) { previewReady = false; }
        });

        countdownText = new TextView(this);
        countdownText.setTextSize(52);
        countdownText.setGravity(Gravity.CENTER);
        countdownText.setVisibility(View.GONE);
        cameraCard.addView(countdownText, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        controls = new LinearLayout(this);
        controls.setOrientation(LinearLayout.VERTICAL);
        controls.setPadding(dp(16), dp(12), dp(16), dp(16));
        // iOS 底部面板风格：顶部两角大圆角 + 半透明深色
        GradientDrawable panelBg = new GradientDrawable();
        panelBg.setColor(Color.argb(150, 12, 12, 14));
        float r = dp(24);
        panelBg.setCornerRadii(new float[]{r, r, r, r, 0, 0, 0, 0});
        controls.setBackground(panelBg);
        FrameLayout.LayoutParams ctrlLp = new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        ctrlLp.gravity = Gravity.BOTTOM;
        root.addView(controls, ctrlLp);

        // 色卡行：只展示原版 11 个观测色值
        origScroll = new HorizontalScrollView(this);
        origScroll.setHorizontalScrollBarEnabled(false);
        origRow = new LinearLayout(this);
        origRow.setOrientation(LinearLayout.HORIZONTAL);
        origRow.setGravity(Gravity.CENTER_VERTICAL);
        origScroll.addView(origRow);
        LinearLayout.LayoutParams origLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        origLp.topMargin = dp(10);
        controls.addView(origScroll, origLp);

        buttonRow = new LinearLayout(this);
        buttonRow.setOrientation(LinearLayout.HORIZONTAL);
        buttonRow.setGravity(Gravity.CENTER_VERTICAL);
        HorizontalScrollView buttonScroll = new HorizontalScrollView(this);
        buttonScroll.setHorizontalScrollBarEnabled(false);
        buttonScroll.addView(buttonRow);
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        btnLp.topMargin = dp(12);
        controls.addView(buttonScroll, btnLp);

        LinearLayout brightRow = new LinearLayout(this);
        brightRow.setOrientation(LinearLayout.HORIZONTAL);
        brightRow.setGravity(Gravity.CENTER_VERTICAL);
        brightnessLabel = new TextView(this);
        brightnessLabel.setText("亮度 " + brightness);
        brightnessLabel.setTextSize(13);
        brightnessBar = new SeekBar(this);
        brightnessBar.setMax(100);
        brightnessBar.setProgress(brightness);
        brightRow.addView(brightnessLabel);
        brightRow.addView(brightnessBar, new LinearLayout.LayoutParams(0,
                ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        tintTargets.add(brightnessLabel);
        LinearLayout.LayoutParams brightLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        brightLp.topMargin = dp(10);
        controls.addView(brightRow, brightLp);

        shutterBtn = new Button(this);
        shutterBtn.setText("拍照");
        shutterBtn.setTextSize(16);
        shutterBtn.setLetterSpacing(0.08f);
        shutterBtn.setTextColor(Color.BLACK);
        shutterBtn.setAllCaps(false);
        // iOS 相机风格：白色圆形快门
        GradientDrawable shutterBg = new GradientDrawable();
        shutterBg.setShape(GradientDrawable.OVAL);
        shutterBg.setColor(Color.WHITE);
        shutterBg.setStroke(dp(4), Color.argb(70, 255, 255, 255));
        shutterBtn.setBackground(shutterBg);
        shutterBtn.setOnClickListener(v -> onShutter());
        LinearLayout.LayoutParams shutterLp = new LinearLayout.LayoutParams(dp(78), dp(78));
        shutterLp.gravity = Gravity.CENTER_HORIZONTAL;
        shutterLp.topMargin = dp(14);
        shutterLp.bottomMargin = dp(2);
        controls.addView(shutterBtn, shutterLp);

        // 右下角齿轮：设置入口（GitHub 点赞 / 关于）
        TextView gearBtn = new TextView(this);
        gearBtn.setText("⚙");
        gearBtn.setTextSize(20);
        gearBtn.setGravity(Gravity.CENTER);
        gearBtn.setTextColor(Color.WHITE);
        gearBtn.setShadowLayer(2f, 0, 1, Color.argb(140, 0, 0, 0));
        GradientDrawable gearBg = new GradientDrawable();
        gearBg.setShape(GradientDrawable.OVAL);
        gearBg.setColor(Color.argb(90, 255, 255, 255));
        gearBtn.setBackground(gearBg);
        gearBtn.setOnClickListener(v -> showAboutDialog());
        FrameLayout.LayoutParams gearLp = new FrameLayout.LayoutParams(dp(44), dp(44));
        gearLp.gravity = Gravity.BOTTOM | Gravity.END;
        gearLp.rightMargin = dp(18);
        gearLp.bottomMargin = dp(22);
        root.addView(gearBtn, gearLp);

        brightnessBar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override public void onStartTrackingTouch(SeekBar s) {}
            @Override public void onStopTrackingTouch(SeekBar s) {}
            @Override public void onProgressChanged(SeekBar s, int progress, boolean fromUser) {
                if (fromUser) {
                    brightness = progress;
                    brightnessLabel.setText("亮度 " + brightness);
                    applyLight();
                    saveState();
                }
            }
        });

        buildOrigRow();
        buildButtonRow();
        applyLight();
        applyTint();
        setContentView(root);
        requestCameraIfNeeded();
        // 勾选了自动检查更新时，启动静默检查（只有发现新版才提示）
        if (sp.getBoolean("auto_update", true)) checkUpdate(true);
    }

    private void loadState() {
        modeCode = sp.getInt("screen_mode", 0);
        topRgb = sp.getInt("top_color", 0xFFF8F0);
        bottomRgb = sp.getInt("bottom_color", 0xE8F2FF);
        brightness = sp.getInt("brightness", 80);
        delaySecs = sp.getInt("delay", 0);
        burstCount = sp.getInt("burst", 1);
        ratioCode = sp.getInt("ratio", 2);
        hd = sp.getBoolean("hd", false);
        sound = sp.getBoolean("sound", true);
        String favCsv = sp.getString("fav_list", "");
        if (favCsv != null && !favCsv.isEmpty()) {
            // 收藏去重：保持顺序，重复色只留一份
            java.util.LinkedHashSet<Integer> favSet = new java.util.LinkedHashSet<>();
            for (String part : favCsv.split(",")) {
                try { favSet.add(Integer.parseInt(part.trim())); } catch (NumberFormatException ignored) {}
            }
            favorites.clear();
            favorites.addAll(favSet);
        }
    }

    private void saveState() {
        sp.edit()
                .putInt("screen_mode", modeCode)
                .putInt("top_color", topRgb)
                .putInt("bottom_color", bottomRgb)
                .putInt("brightness", brightness)
                .putInt("delay", delaySecs)
                .putInt("burst", burstCount)
                .putInt("ratio", ratioCode)
                .putBoolean("hd", hd)
                .putBoolean("sound", sound)
                .putString("fav_list", join(favorites))
                .apply();
    }

    private static String join(List<Integer> list) {
        StringBuilder sb = new StringBuilder();
        for (int v : list) {
            if (sb.length() > 0) sb.append(',');
            sb.append(v);
        }
        return sb.toString();
    }

    private void applyPickedColor(int color) {
        topRgb = color;
        bottomRgb = color;
        applyLight();
        applyTint();
        saveState();
    }

    /** 色卡行：11 个原版观测色 + 收藏色(★) + 自定义/收藏按钮。 */
    private void buildOrigRow() {
        origRow.removeAllViews();
        java.util.HashSet<Integer> shown = new java.util.HashSet<>();
        int n = core.originalPresetCount();
        for (int i = 0; i < n; i++) {
            int rgb = 0;
            int[] arr = core.originalPresetRgb(i);
            if (arr != null && arr.length == 3) {
                rgb = Color.rgb(arr[0], arr[1], arr[2]);
            }
            final int color = rgb;
            shown.add(color);
            origRow.addView(swatch(color, false, v -> applyPickedColor(color)));
        }
        // 收藏色：与原版重复的不再重复显示
        for (int fav : favorites) {
            if (shown.contains(fav)) continue;
            shown.add(fav);
            final int color = fav;
            origRow.addView(swatch(color, true, v -> {
                topRgb = color;
                bottomRgb = color;
                applyLight();
                applyTint();
                saveState();
            }));
        }
        // 自定义取色：HSV 三滑块对话框
        origRow.addView(textButton("自定义", v -> showCustomColorDialog()));
        // 收藏当前色
        origRow.addView(textButton("★收藏", v -> {
            if (favorites.contains(topRgb)) {
                Toast.makeText(this, "已收藏", Toast.LENGTH_SHORT).show();
                return;
            }
            if (favorites.size() >= 12) favorites.remove(favorites.size() - 1);
            favorites.add(0, topRgb);
            saveState();
            buildOrigRow();
        }));
    }

    private View swatch(int rgb, boolean fav, View.OnClickListener listener) {
        Button b = new Button(this);
        b.setText(fav ? "★" : "");
        b.setTextSize(10);
        b.setTextColor(fav ? Color.WHITE : Color.argb(120, 255, 255, 255));
        b.setPadding(0, 0, 0, 0);
        b.setShadowLayer(1.5f, 0, 1, Color.argb(120, 0, 0, 0));
        // iOS 色卡：圆形 + 细白描边 + 柔和阴影感
        GradientDrawable bg = new GradientDrawable();
        bg.setShape(GradientDrawable.OVAL);
        bg.setColor(rgb);
        bg.setStroke(dp(2), Color.argb(190, 255, 255, 255));
        b.setBackground(bg);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(40), dp(40));
        lp.rightMargin = dp(8);
        b.setLayoutParams(lp);
        b.setOnClickListener(listener);
        return b;
    }

    /** 自定义取色：HSV 三滑块对话框。 */
    private void showCustomColorDialog() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20), dp(16), dp(20), dp(16));
        final SeekBar hs = new SeekBar(this); hs.setMax(360); hs.setProgress(0);
        final SeekBar ss = new SeekBar(this); ss.setMax(100); ss.setProgress(80);
        final SeekBar vs = new SeekBar(this); vs.setMax(100); vs.setProgress(100);
        final View chip = new View(this);
        chip.setMinimumHeight(dp(36));
        final TextView label = new TextView(this);
        label.setTextSize(13);
        SeekBar.OnSeekBarChangeListener upd = new SeekBar.OnSeekBarChangeListener() {
            @Override public void onStartTrackingTouch(SeekBar s) {}
            @Override public void onStopTrackingTouch(SeekBar s) {}
            @Override public void onProgressChanged(SeekBar s, int p, boolean u) {
                int rgb = core.hsvToRgb(hs.getProgress(), ss.getProgress() / 100f, vs.getProgress() / 100f) & 0xFFFFFF;
                chip.setBackgroundColor(rgb);
                label.setText(String.format(Locale.CHINA, "#%06X", rgb));
            }
        };
        hs.setOnSeekBarChangeListener(upd);
        ss.setOnSeekBarChangeListener(upd);
        vs.setOnSeekBarChangeListener(upd);
        box.addView(label);
        box.addView(chip, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(36)));
        box.addView(new TextView(this));
        box.addView(hs); box.addView(ss); box.addView(vs);
        int rgb0 = core.hsvToRgb(0, 0.8f, 1f) & 0xFFFFFF;
        chip.setBackgroundColor(rgb0);
        label.setText(String.format(Locale.CHINA, "#%06X", rgb0));

        new android.app.AlertDialog.Builder(this)
                .setTitle("自定义补光色 (HSV)")
                .setView(box)
                .setPositiveButton("应用", (d, w) -> {
                    int c = core.hsvToRgb(hs.getProgress(), ss.getProgress() / 100f, vs.getProgress() / 100f) & 0xFFFFFF;
                    topRgb = c;
                    bottomRgb = c;
                    applyLight();
                    applyTint();
                    saveState();
                })
                .setNegativeButton("取消", null)
                .show();
    }

    private void buildButtonRow() {
        buttonRow.removeAllViews();
        buttonRow.addView(textButton(modeLabel(), v -> {
            modeCode = (modeCode + 1) % 3;
            applyLight();
            saveState();
            buildButtonRow();
        }));
        buttonRow.addView(textButton(getString(R.string.delay_fmt, delaySecs), v -> {
            delaySecs = core.nextDelayStep((byte) delaySecs);
            saveState();
            buildButtonRow();
        }));
        buttonRow.addView(textButton(burstCount == 1 ? "单拍" : "三连拍", v -> {
            burstCount = burstCount == 1 ? 3 : 1;
            saveState();
            buildButtonRow();
        }));
        buttonRow.addView(textButton("比例 " + RATIO_LABELS[ratioCode - 1], v -> {
            ratioCode = ratioCode >= 4 ? 1 : ratioCode + 1;
            resizeCameraCard();
            saveState();
            buildButtonRow();
        }));
        buttonRow.addView(textButton(cameraId == 1 ? "前摄" : "后摄", v -> {
            // 切摄前先取消进行中的倒计时/连拍，避免旧相机回调干扰新相机
            if (shutterHandle != 0) {
                core.shutterCancel(shutterHandle);
                core.shutterFree(shutterHandle);
                shutterHandle = 0;
                handler.removeCallbacks(shutterLoop);
                countdownText.setVisibility(View.GONE);
            }
            cameraId = cameraId == 1 ? 0 : 1;
            openCamera();
            buildButtonRow();
        }));
        buttonRow.addView(textButton(hd ? "HD" : "SD", v -> {
            hd = !hd;
            openCamera();
            saveState();
            buildButtonRow();
        }));
        buttonRow.addView(textButton(sound ? "声开" : "声关", v -> {
            sound = !sound;
            saveState();
            buildButtonRow();
        }));
    }

    private String modeLabel() {
        switch (modeCode) {
            case 1: return "上下渐变";
            case 2: return "上下分屏";
            default: return "全屏";
        }
    }

    private Button textButton(String text, View.OnClickListener listener) {
        Button b = new Button(this);
        b.setText(text);
        b.setTextSize(13);
        b.setAllCaps(false);
        b.setSingleLine(true);
        b.setPadding(dp(14), 0, dp(14), 0);
        b.setBackground(pillBg(true));
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(dp(86), dp(36));
        lp.rightMargin = dp(8);
        b.setLayoutParams(lp);
        b.setOnClickListener(listener);
        tintTargets.add(b);
        return b;
    }

    /** iOS 胶囊按钮底：深色补光下白雾底，浅色补光下黑雾底。 */
    private GradientDrawable pillBg(boolean dark) {
        GradientDrawable bg = new GradientDrawable();
        bg.setCornerRadius(dp(18));
        bg.setColor(dark ? Color.argb(72, 255, 255, 255) : Color.argb(46, 0, 0, 0));
        return bg;
    }

    /** 预览卡圆角裁剪（对 SurfaceView 硬件层同样生效）。 */
    private void roundCardCorners(FrameLayout card, float radius) {
        card.setOutlineProvider(new ViewOutlineProvider() {
            @Override public void getOutline(View view, Outline outline) {
                outline.setRoundRect(0, 0, view.getWidth(), view.getHeight(), radius);
            }
        });
        card.setClipToOutline(true);
    }

    /** 对应原版 DragCardView：预览卡可自由拖动。 */
    private void enableCardDrag(FrameLayout card) {
        final float[] down = new float[2];
        final int[] startMargin = new int[2];
        card.setOnTouchListener((v, ev) -> {
            switch (ev.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    down[0] = ev.getRawX();
                    down[1] = ev.getRawY();
                    FrameLayout.LayoutParams lp0 = (FrameLayout.LayoutParams) v.getLayoutParams();
                    startMargin[0] = lp0.leftMargin;
                    startMargin[1] = lp0.topMargin;
                    return true;
                case MotionEvent.ACTION_MOVE: {
                    FrameLayout.LayoutParams lp = (FrameLayout.LayoutParams) v.getLayoutParams();
                    int maxX = getResources().getDisplayMetrics().widthPixels - v.getWidth();
                    int maxY = getResources().getDisplayMetrics().heightPixels - v.getHeight();
                    lp.leftMargin = Math.max(0, Math.min(maxX,
                            startMargin[0] + (int) (ev.getRawX() - down[0])));
                    lp.topMargin = Math.max(0, Math.min(maxY,
                            startMargin[1] + (int) (ev.getRawY() - down[1])));
                    lp.gravity = Gravity.TOP | Gravity.START;
                    v.setLayoutParams(lp);
                    return true;
                }
                default:
                    return false;
            }
        });
    }

    private void applyTint() {
        boolean dark = core.isDarkColor(Color.argb(255,
                Color.red(topRgb), Color.green(topRgb), Color.blue(topRgb)));
        int fg = dark ? Color.WHITE : Color.BLACK;
        for (View v : tintTargets) {
            if (v instanceof Button) {
                ((Button) v).setTextColor(fg);
                v.setBackground(pillBg(dark));
            } else if (v instanceof TextView) {
                ((TextView) v).setTextColor(fg);
            }
        }
        countdownText.setTextColor(fg);
        // 快门保持 iOS 白色圆钮，文字始终黑色
        shutterBtn.setTextColor(Color.BLACK);
        GradientDrawable shutterBg = new GradientDrawable();
        shutterBg.setShape(GradientDrawable.OVAL);
        shutterBg.setColor(Color.WHITE);
        shutterBg.setStroke(dp(4), dark ? Color.argb(90, 255, 255, 255) : Color.argb(60, 0, 0, 0));
        shutterBtn.setBackground(shutterBg);
    }

    /** 用 Rust 核心计算渐变采样并用 WindowManager 设置亮度。 */
    private void applyLight() {
        lightView.setGradient(core.renderColumn(modeCode, 0.5f, topRgb, bottomRgb, 100, 64));
        float w = core.windowBrightness((byte) brightness, false);
        if (w >= 0f) {
            WindowManager.LayoutParams lp = getWindow().getAttributes();
            lp.screenBrightness = Math.max(0.01f, Math.min(1.0f, w));
            getWindow().setAttributes(lp);
        }
        if (lightView != null) lightView.invalidate();
    }

    private void resizeCameraCard() {
        // 与原版 ZoomManager 默认一致：预览宽度 = 屏宽一半
        int cardW = getResources().getDisplayMetrics().widthPixels / 2;
        int cardH = core.ratioHeight(ratioCode, cardW,
                getResources().getDisplayMetrics().widthPixels,
                getResources().getDisplayMetrics().heightPixels);
        FrameLayout.LayoutParams lp = (FrameLayout.LayoutParams) cameraCard.getLayoutParams();
        lp.width = cardW;
        lp.height = cardH;
        lp.gravity = Gravity.TOP | Gravity.CENTER_HORIZONTAL;
        cameraCard.setLayoutParams(lp);
        openCamera();
    }

    private void requestCameraIfNeeded() {
        if (checkSelfPermission(android.Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            openCamera();
        } else {
            requestPermissions(new String[]{android.Manifest.permission.CAMERA}, REQ_CAMERA);
        }
    }

    @Override
    public void onRequestPermissionsResult(int req, String[] perms, int[] results) {
        if (req == REQ_CAMERA && results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) {
            openCamera();
        } else {
            Toast.makeText(this, R.string.perm_needed, Toast.LENGTH_LONG).show();
        }
    }

    private void openCamera() {
        if (checkSelfPermission(android.Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            return;
        }
        releaseCamera();
        try {
            camera = Camera.open(cameraId);
            Camera.Parameters p = camera.getParameters();
            int targetRatio = ratioValue(ratioCode);
            int wantPreviewW = getResources().getDisplayMetrics().widthPixels / 2;
            Camera.Size best = pickPreviewSize(p.getSupportedPreviewSizes(), targetRatio, wantPreviewW);
            if (best != null) p.setPreviewSize(best.width, best.height);
            Camera.Size pic = pickSize(p.getSupportedPictureSizes(), targetRatio, hd);
            if (pic != null) p.setPictureSize(pic.width, pic.height);
            camera.setParameters(p);
            // 标准 Camera1 预览旋转公式（竖屏 degrees=0）：前摄需补偿系统镜像
            Camera.getCameraInfo(cameraId, cameraInfo);
            int displayOri = cameraInfo.facing == Camera.CameraInfo.CAMERA_FACING_FRONT
                    ? (360 - cameraInfo.orientation) % 360
                    : cameraInfo.orientation % 360;
            camera.setDisplayOrientation(displayOri);
            if (previewReady) startPreview();
        } catch (Exception e) {
            camera = null;
            Toast.makeText(this, "相机不可用: " + e.getMessage(), Toast.LENGTH_SHORT).show();
        }
    }

    private static int ratioValue(int code) {
        switch (code) {
            case 1: return 1;
            case 3: return 16 * 1000 / 9;
            case 4: return 9 * 1000 / 16;
            default: return 4 * 1000 / 3;
        }
    }

    private static Camera.Size pickSize(List<Camera.Size> sizes, int targetThousandths, boolean small) {
        if (sizes == null || sizes.isEmpty()) return null;
        Camera.Size match = null;
        for (Camera.Size s : sizes) {
            if (s.height == 0) continue;
            int r = s.width * 1000 / s.height;
            if (Math.abs(r - targetThousandths) <= 60) {
                if (match == null || (small ? s.width < match.width : s.width > match.width)) {
                    match = s;
                }
            }
        }
        if (match == null) return sizes.get(0);
        return match;
    }

    /** 预览尺寸：比例匹配下选“最接近但不小于目标宽度”的档，避免预览过糊。 */
    private static Camera.Size pickPreviewSize(List<Camera.Size> sizes, int targetThousandths, int wantWidth) {
        if (sizes == null || sizes.isEmpty()) return null;
        Camera.Size best = null;
        for (Camera.Size s : sizes) {
            if (s.height == 0) continue;
            int r = s.width * 1000 / s.height;
            if (Math.abs(r - targetThousandths) > 60) continue;
            if (s.width >= wantWidth && (best == null || s.width < best.width)) best = s;
        }
        if (best == null) {
            for (Camera.Size s : sizes) {
                if (s.height == 0) continue;
                int r = s.width * 1000 / s.height;
                if (Math.abs(r - targetThousandths) <= 60 && (best == null || s.width > best.width)) best = s;
            }
        }
        return best != null ? best : sizes.get(0);
    }

    private void startPreview() {
        if (camera == null || !previewReady) return;
        try {
            camera.setPreviewDisplay(previewView.getHolder());
            camera.startPreview();
            previewActive = true;
        } catch (Exception ignored) {
            previewActive = false;
        }
    }

    private void releaseCamera() {
        camGen++; // 使所有挂起的旧重试与旧回调失效
        if (camera != null) {
            try { camera.stopPreview(); } catch (Exception ignored) {}
            try { camera.release(); } catch (Exception ignored) {}
            camera = null;
        }
        previewActive = false;
    }

    private void onShutter() {
        if (shutterHandle != 0) return; // 拍摄中
        shutterHandle = core.shutterNew(delaySecs, burstCount, 600L);
        if (shutterHandle == 0) return;
        core.shutterStart(shutterHandle);
        lastTickMs = System.currentTimeMillis();
        captureStartMs = lastTickMs;
        if (delaySecs > 0) {
            countdownText.setVisibility(View.VISIBLE);
            countdownText.setText(String.valueOf(delaySecs));
        }
        handler.post(shutterLoop);
    }

    private final Runnable shutterLoop = new Runnable() {
        @Override public void run() {
            if (shutterHandle == 0) return;
            long now = System.currentTimeMillis();
            long delta = Math.max(0, now - lastTickMs);
            lastTickMs = now;
            int[] events = core.shutterTick(shutterHandle, delta, 32);
            if (delaySecs > 0) {
                int left = delaySecs - (int) ((now - captureStartMs) / 1000);
                countdownText.setText(left > 0 ? String.valueOf(left) : "");
            }
            if (events != null) {
                for (int packed : events) {
                    int code = packed >> 8;
                    if (code == 2) {
                        takePicture();
                    } else if (code == 3) {
                        countdownText.setVisibility(View.GONE);
                        core.shutterFree(shutterHandle);
                        shutterHandle = 0;
                        return;
                    }
                }
            }
            handler.postDelayed(this, 50);
        }
    };

    private void takePicture() {
        takePicture(0);
    }

    /**
     * Camera1 的 takePicture 要求预览处于激活态，否则抛 "takePicture failed"。
     * 连拍间隔（600ms）可能短于上一张的预览恢复时间，这里：
     * 1) 每次拍摄前确保预览已启动；
     * 2) 预览未就绪时延迟重试（最多 8 次，约 1.2s）；
     * 3) 回调里先恢复预览再做耗时解码/入库，避免挤占下一张连拍；
     * 4) 所有重试与回调都绑定相机代次，切摄后旧的自动作废。
     */
    private void takePicture(final int attempt) {
        if (camera == null) return;
        final int gen = camGen;
        if (!previewActive) startPreview();
        if (!previewActive) {
            if (attempt < 8) {
                handler.postDelayed(() -> { if (gen == camGen) takePicture(attempt + 1); }, 150);
            } else {
                Toast.makeText(this, "预览未就绪，请稍后再拍", Toast.LENGTH_SHORT).show();
            }
            return;
        }
        try {
            capFacing = cameraInfo.facing;
            capOrientation = cameraInfo.orientation;
            camera.takePicture(null, null, (data, cam) -> {
                if (gen != camGen) return; // 相机已被切换/释放，丢弃旧回调
                boolean resumed = false;
                try { cam.startPreview(); resumed = true; } catch (Exception ignored) {}
                previewActive = resumed;
                if (!resumed) {
                    handler.postDelayed(() -> { if (gen == camGen) startPreview(); }, 200);
                }
                // 预览已先恢复，再做耗时的解码与入库，不挤占连拍节奏
                Bitmap shot = correctOrientation(data);
                if (shot != null) saveToGallery(shot);
                if (sound) {
                    handler.post(() -> {
                        android.media.MediaActionSound s = new android.media.MediaActionSound();
                        s.play(android.media.MediaActionSound.SHUTTER_CLICK);
                        s.release();
                    });
                }
            });
            previewActive = false; // takePicture 会自动停止预览
        } catch (Exception e) {
            previewActive = false;
            if (attempt < 8) {
                startPreview();
                handler.postDelayed(() -> { if (gen == camGen) takePicture(attempt + 1); }, 200);
            } else {
                Toast.makeText(this, "拍摄失败: " + e.getMessage(), Toast.LENGTH_SHORT).show();
            }
        }
    }

    /**
     * 所见即所得校正：JPEG 像素处于传感器原始方向（BitmapFactory 不应用 EXIF），
     * 按 cameraInfo.orientation 旋转；前摄预览是系统镜像画面，再水平翻转对齐。
     * 后摄：rotate(orientation) == 预览；前摄：mirror(rotate(orientation)) == 预览。
     * 使用拍摄瞬间的朝向快照（capFacing/capOrientation），切摄后旧照片解码也不会错。
     */
    private Bitmap correctOrientation(byte[] data) {
        Bitmap src = BitmapFactory.decodeByteArray(data, 0, data.length);
        if (src == null) return null;
        Matrix m = new Matrix();
        m.postRotate(capOrientation);
        if (capFacing == Camera.CameraInfo.CAMERA_FACING_FRONT) {
            m.postScale(-1f, 1f);
        }
        try {
            return Bitmap.createBitmap(src, 0, 0, src.getWidth(), src.getHeight(), m, true);
        } catch (Exception e) {
            return src;
        }
    }

    private void saveToGallery(Bitmap bmp) {
        try {
            String ts = new SimpleDateFormat("yyyyMMdd_HHmmss_SSS", Locale.CHINA).format(new Date());
            ContentValues values = new ContentValues();
            values.put(MediaStore.Images.Media.DISPLAY_NAME, "猫补灯_" + ts + ".jpg");
            values.put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg");
            values.put(MediaStore.Images.Media.RELATIVE_PATH,
                    Environment.DIRECTORY_PICTURES + "/猫补灯");
            ContentResolver resolver = getContentResolver();
            Uri uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values);
            if (uri == null) return;
            try (OutputStream os = resolver.openOutputStream(uri)) {
                if (os != null) bmp.compress(Bitmap.CompressFormat.JPEG, 92, os);
            }
            handler.post(() -> Toast.makeText(this, R.string.saved, Toast.LENGTH_SHORT).show());
        } catch (Exception e) {
            handler.post(() -> Toast.makeText(this, R.string.save_failed, Toast.LENGTH_SHORT).show());
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (checkSelfPermission(android.Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED
                && camera == null) {
            openCamera();
        }
    }

    @Override
    protected void onPause() {
        if (shutterHandle != 0) {
            core.shutterCancel(shutterHandle);
            core.shutterFree(shutterHandle);
            shutterHandle = 0;
            handler.removeCallbacks(shutterLoop);
        }
        releaseCamera();
        super.onPause();
    }

    /** 关于：版本号 + 自动检查更新开关 + 检查更新 + 反馈问题。 */
    private void showAboutDialog() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(20), dp(16), dp(20), dp(8));
        TextView name = new TextView(this);
        name.setText(getString(R.string.app_name) + "  " + currentVersion());
        name.setTextSize(14);
        CheckBox auto = new CheckBox(this);
        auto.setText("自动检查更新");
        auto.setTextSize(14);
        auto.setChecked(sp.getBoolean("auto_update", true));
        auto.setOnCheckedChangeListener((b, checked) ->
                sp.edit().putBoolean("auto_update", checked).apply());
        LinearLayout.LayoutParams autoLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        autoLp.topMargin = dp(6);
        auto.setLayoutParams(autoLp);
        LinearLayout btnLine = new LinearLayout(this);
        btnLine.setOrientation(LinearLayout.HORIZONTAL);
        Button check = new Button(this);
        check.setText("检查更新");
        check.setAllCaps(false);
        check.setTextSize(13);
        check.setOnClickListener(v -> checkUpdate(false));
        Button feedback = new Button(this);
        feedback.setText("⭐ 去 GitHub 点 star");
        feedback.setAllCaps(false);
        feedback.setTextSize(13);
        feedback.setOnClickListener(v -> openGitHub());
        LinearLayout.LayoutParams fbLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        fbLp.leftMargin = dp(12);
        feedback.setLayoutParams(fbLp);
        btnLine.addView(check);
        btnLine.addView(feedback);
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        btnLp.topMargin = dp(10);
        btnLine.setLayoutParams(btnLp);
        box.addView(name);
        box.addView(auto);
        box.addView(btnLine);
        new android.app.AlertDialog.Builder(this)
                .setTitle("关于")
                .setView(box)
                .setNegativeButton("关闭", null)
                .show();
    }

    private void openGitHub() {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(GITHUB_URL)));
        } catch (Exception e) {
            Toast.makeText(this, "未找到可用的浏览器", Toast.LENGTH_SHORT).show();
        }
    }

    private String currentVersion() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (Exception e) {
            return "?";
        }
    }

    /**
     * 检查更新：后台依次尝试 UPDATE_URLS 里的源（raw → jsDelivr → fastly.jsDelivr），
     * 拉取 JSON {"latest":"x.y.z","apk":"https://..."}。
     * silent=true（启动时自动检查）时静默进行，只有发现新版本才提示。
     */
    private void checkUpdate(boolean silent) {
        if (!silent) Toast.makeText(this, "正在检查更新…", Toast.LENGTH_SHORT).show();
        new Thread(() -> {
            String latest = null;
            String apk = null;
            for (String url : UPDATE_URLS) {
                try {
                    long t0 = android.os.SystemClock.elapsedRealtime();
                    java.net.HttpURLConnection conn = (java.net.HttpURLConnection)
                            new java.net.URL(url).openConnection();
                    conn.setConnectTimeout(6000);
                    conn.setReadTimeout(6000);
                    try (java.io.BufferedReader r = new java.io.BufferedReader(
                            new java.io.InputStreamReader(conn.getInputStream(), "UTF-8"))) {
                        StringBuilder sb = new StringBuilder();
                        String line;
                        while ((line = r.readLine()) != null) sb.append(line);
                        org.json.JSONObject json = new org.json.JSONObject(sb.toString());
                        latest = json.optString("latest", null);
                        apk = json.optString("apk", null);
                    }
                    android.util.Log.i("CatLight", "update-check ok " + url
                            + " latest=" + latest
                            + " cost=" + (android.os.SystemClock.elapsedRealtime() - t0) + "ms");
                    if (latest != null) break;
                } catch (Exception e) {
                    android.util.Log.w("CatLight", "update-check fail " + url + " : " + e);
                }
            }
            final String fLatest = latest;
            final String fApk = apk;
            handler.post(() -> {
                if (fLatest == null) {
                    if (!silent) {
                        Toast.makeText(this, "检查更新失败，请检查网络", Toast.LENGTH_SHORT).show();
                    }
                    return;
                }
                if (isNewer(fLatest, currentVersion())) {
                    Toast.makeText(this, "发现新版本 " + fLatest + "，前往下载", Toast.LENGTH_LONG).show();
                    String target = fApk != null ? fApk : GITHUB_URL;
                    try {
                        startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(target)));
                    } catch (Exception ignored) {}
                } else if (!silent) {
                    Toast.makeText(this, "已是最新版本 " + currentVersion(), Toast.LENGTH_SHORT).show();
                }
            });
        }).start();
    }

    /** 语义化版本比较：1.2.10 > 1.2.9；兼容 "v" 前缀。 */
    private static boolean isNewer(String latest, String current) {
        String a = latest.trim().replaceFirst("(?i)^v", "");
        String b = current.trim().replaceFirst("(?i)^v", "");
        String[] pa = a.split("\\."), pb = b.split("\\.");
        try {
            for (int i = 0; i < Math.max(pa.length, pb.length); i++) {
                int x = i < pa.length ? Integer.parseInt(pa[i].trim()) : 0;
                int y = i < pb.length ? Integer.parseInt(pb[i].trim()) : 0;
                if (x != y) return x > y;
            }
        } catch (NumberFormatException e) {
            return !a.equals(b);
        }
        return false;
    }

    private int dp(int v) {
        return (int) (v * getResources().getDisplayMetrics().density);
    }

    /** 用 Rust 核心 renderColumn 的输出构造全屏/上下渐变背景。 */
    private final class LightView extends View {
        private LinearGradient gradient;
        private byte[] lastBytes;

        LightView(Context ctx) { super(ctx); }

        void setGradient(byte[] rgbBytes) {
            if (rgbBytes == null || rgbBytes.length < 6) return;
            lastBytes = rgbBytes;
            int n = rgbBytes.length / 3;
            int[] colors = new int[n];
            for (int i = 0; i < n; i++) {
                colors[i] = Color.rgb(rgbBytes[i * 3] & 0xFF,
                        rgbBytes[i * 3 + 1] & 0xFF, rgbBytes[i * 3 + 2] & 0xFF);
            }
            int h = Math.max(1, getHeight());
            if (modeCode == 2) {
                // 硬切分屏：用两倍同色停靠点
                int mid = colors.length / 2;
                int[] stops = new int[n * 2];
                float[] pos = new float[n * 2];
                for (int i = 0; i < n; i++) {
                    int c = i < mid ? colors[0] : colors[n - 1];
                    stops[i * 2] = c; pos[i * 2] = i / (float) (n - 1);
                    stops[i * 2 + 1] = c; pos[i * 2 + 1] = (i + 1) / (float) n;
                }
                gradient = new LinearGradient(0, 0, 0, h, stops, pos, Shader.TileMode.CLAMP);
            } else {
                gradient = new LinearGradient(0, 0, 0, h, colors, null, Shader.TileMode.CLAMP);
            }
        }

        @Override
        protected void onSizeChanged(int w, int h, int oldw, int oldh) {
            super.onSizeChanged(w, h, oldw, oldh);
            if (lastBytes != null) setGradient(lastBytes);
        }

        @Override
        protected void onDraw(android.graphics.Canvas canvas) {
            if (gradient != null) {
                android.graphics.Paint p = new android.graphics.Paint();
                p.setShader(gradient);
                canvas.drawPaint(p);
            } else {
                canvas.drawColor(topRgb);
            }
        }
    }
}
