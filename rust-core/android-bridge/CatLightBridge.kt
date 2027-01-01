package com.example.catlight.core

/**
 * Kotlin 侧 JNI 桥接：只声明 ABI，不含原 App 任何代码。
 * 编译出 libcatlight_core.so 后放到 app/src/main/jniLibs/<abi>/ 即可。
 *
 * 包名 com.example.catlight.core 需与 catlight_jni.c 中的 JNI 导出名保持一致。
 */
object CatLightBridge {
    init {
        System.loadLibrary("catlight_core")
    }

    external fun version(): String
    external fun hsvToRgb(h: Float, s: Float, v: Float): Int
    external fun presetCount(): Int
    external fun presetRgb(index: Int): IntArray
    external fun presetName(index: Int): String

    /** 判断补光色是否为深色：true 表示工具图标应用白色。 */
    external fun isDarkColor(rgb: Int): Boolean

    /** 返回长度为 height * 3 的 RGB 字节数组（自上而下），可直接喂给补光预览 Bitmap。 */
    external fun renderColumn(
        modeCode: Int, // 0=全屏, 1=上下线性渐变, 2=上下硬切分屏
        splitRatio: Float,
        topRgb: Int,
        bottomRgb: Int,
        brightnessSlider: Int,
        height: Int,
    ): ByteArray

    /** 与 WindowManager.LayoutParams.screenBrightness 对齐；followSystem 时返回 -1f。 */
    external fun windowBrightness(brightnessSlider: Int, followSystem: Boolean): Float

    external fun filterCount(): Int
    external fun filterNameAt(index: Int): String
    external fun filterIndexByName(name: String): Int
    external fun ratioHeight(code: Int, width: Int, screenWidth: Int, screenHeight: Int): Int
    external fun nextDelayStep(currentSecs: Int): Int

    external fun shutterNew(delaySecs: Int, burstCount: Int, burstIntervalMs: Long): Long
    external fun shutterFree(handle: Long)
    external fun shutterStart(handle: Long)
    external fun shutterCancel(handle: Long)
    external fun shutterState(handle: Long): Int

    /** 返回事件码数组：1=倒计时, 2=拍摄(index), 3=完成；高 8 位为事件码，低 8 位为张数索引。 */
    external fun shutterTick(handle: Long, elapsedMs: Long, capacity: Int): IntArray
}

/** 补光状态快照（由原生 UI 层维护并传给 Rust 核心计算）。 */
data class LightSnapshot(
    val modeCode: Int = 0,
    val splitRatio: Float = 0.5f,
    val topRgb: Int = 0xFFF8F0,
    val bottomRgb: Int = 0xE8F2FF,
    val brightnessSlider: Int = 80,
    val followSystem: Boolean = false,
)

/** 使用示例（放在你自己的 Activity/ViewModel 中）： */
class CatLightController {
    private val bridge = CatLightBridge

    fun previewColumn(snapshot: LightSnapshot, height: Int): ByteArray =
        bridge.renderColumn(
            snapshot.modeCode,
            snapshot.splitRatio,
            snapshot.topRgb,
            snapshot.bottomRgb,
            snapshot.brightnessSlider,
            height,
        )

    /** 直接设置当前 Activity 窗口亮度，等价于原 App 的 SysUtil.setAppScreenBrightness。 */
    fun applyWindowBrightness(snapshot: LightSnapshot, apply: (Float) -> Unit) {
        val value = bridge.windowBrightness(snapshot.brightnessSlider, snapshot.followSystem)
        if (value >= 0f) apply(value.coerceIn(0.01f, 1.0f))
    }

    fun startTripleBurst(delaySecs: Int = 3): Long {
        val handle = bridge.shutterNew(delaySecs, 3, 600L)
        bridge.shutterStart(handle)
        return handle
    }
}
