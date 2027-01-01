package com.example.catlight.core;

/**
 * JNI 声明层：实例方法签名与 rust-core/android-bridge/catlight_jni.c 完全一致。
 * 仅声明 ABI，不含原 App 任何代码。
 */
public final class CatLightBridge {
    public static final CatLightBridge INSTANCE = new CatLightBridge();

    private CatLightBridge() {
        System.loadLibrary("catlight_core");
    }

    public native String version();
    public native int hsvToRgb(float h, float s, float v);
    public native int presetCount();
    public native int[] presetRgb(int index);
    public native String presetName(int index);
    /** 原版 App 观测到的 11 个色值（ColorAdapter colors 数组）。 */
    public native int originalPresetCount();
    public native int[] originalPresetRgb(int index);
    public native boolean isDarkColor(int rgb);

    /** modeCode: 0=全屏, 1=上下线性渐变, 2=上下硬切分屏。 */
    public native byte[] renderColumn(int modeCode, float splitRatio,
                                      int topRgb, int bottomRgb,
                                      int brightnessSlider, int height);

    /** followSystem 时返回 -1f。 */
    public native float windowBrightness(int brightnessSlider, boolean followSystem);

    public native int filterCount();
    public native String filterNameAt(int index);
    public native int filterIndexByName(String name);
    public native int ratioHeight(int code, int width, int screenWidth, int screenHeight);
    public native int nextDelayStep(int currentSecs);

    public native long shutterNew(int delaySecs, int burstCount, long burstIntervalMs);
    public native void shutterFree(long handle);
    public native void shutterStart(long handle);
    public native void shutterCancel(long handle);
    public native int shutterState(long handle);

    /** 事件码数组：高 8 位事件码(1=倒计时,2=拍摄,3=完成)，低 8 位张数索引。 */
    public native int[] shutterTick(long handle, long elapsedMs, int capacity);
}
