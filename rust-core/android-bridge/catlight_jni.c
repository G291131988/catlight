/*
 * JNI 胶水层：把 Kotlin 的 external fun 映射到 Rust 核心的 C ABI (cl_*).
 * 编译到 libcatlight_core.so 需要 Android NDK + Rust android targets；
 * 头文件 jni.h 由 NDK 提供。
 */
#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

extern const char *cl_version(void);
extern uint32_t cl_hsv_to_rgb(float h, float s, float v);
extern int32_t cl_is_dark_color(uint32_t rgb);
extern int32_t cl_preset_count(void);
extern int32_t cl_preset_at(int32_t index, uint8_t *out_rgb, char *out_name, int32_t cap);
extern int32_t cl_original_preset_count(void);
extern int32_t cl_original_preset_at(int32_t index, uint8_t *out_rgb, char *out_name, int32_t cap);
extern int32_t cl_render_column(int32_t mode_code, float split_ratio,
                                uint32_t top_rgb, uint32_t bottom_rgb,
                                uint8_t brightness, int32_t height, uint8_t *out);
extern float cl_window_brightness(uint8_t brightness_slider, int32_t follow_system);
extern int32_t cl_filter_count(void);
extern int32_t cl_filter_name_at(int32_t index, char *out_name, int32_t cap);
extern int32_t cl_filter_index_by_name(const char *name);
extern uint32_t cl_ratio_height(int32_t code, uint32_t width, uint32_t screen_w, uint32_t screen_h);
extern uint8_t cl_next_delay_step(uint8_t current);
extern void *cl_shutter_new(uint8_t delay_secs, uint8_t burst_count, uint64_t interval_ms);
extern void cl_shutter_free(void *ptr);
extern int32_t cl_shutter_start(void *ptr);
extern int32_t cl_shutter_cancel(void *ptr);
extern int32_t cl_shutter_tick(void *ptr, uint64_t elapsed_ms,
                               uint8_t *events, uint8_t *indices, int32_t cap);
extern int32_t cl_shutter_state(void *ptr);

#define CL_PKG "com/example/catlight/core/CatLightBridge"

JNIEXPORT jstring JNICALL
Java_com_example_catlight_core_CatLightBridge_version(JNIEnv *env, jobject thiz) {
    (void)thiz;
    return (*env)->NewStringUTF(env, cl_version());
}

JNIEXPORT jint JNICALL
Java_com_example_catlight_core_CatLightBridge_hsvToRgb(JNIEnv *env, jobject thiz,
                                                       jfloat h, jfloat s, jfloat v) {
    (void)env; (void)thiz;
    return (jint)cl_hsv_to_rgb(h, s, v);
}

JNIEXPORT jint JNICALL
Java_com_example_catlight_core_CatLightBridge_presetCount(JNIEnv *env, jobject thiz) {
    (void)env; (void)thiz;
    return cl_preset_count();
}

JNIEXPORT jintArray JNICALL
Java_com_example_catlight_core_CatLightBridge_presetRgb(JNIEnv *env, jobject thiz, jint index) {
    (void)thiz;
    uint8_t rgb[3] = {0, 0, 0};
    if (cl_preset_at(index, rgb, NULL, 0) != 0) {
        return NULL;
    }
    jintArray out = (*env)->NewIntArray(env, 3);
    if (out == NULL) return NULL;
    jint vals[3] = {rgb[0], rgb[1], rgb[2]};
    (*env)->SetIntArrayRegion(env, out, 0, 3, vals);
    return out;
}

JNIEXPORT jstring JNICALL
Java_com_example_catlight_core_CatLightBridge_presetName(JNIEnv *env, jobject thiz, jint index) {
    (void)thiz;
    char buf[64] = {0};
    uint8_t rgb[3];
    if (cl_preset_at(index, rgb, buf, (int32_t)sizeof(buf)) != 0) {
        return NULL;
    }
    return (*env)->NewStringUTF(env, buf);
}

JNIEXPORT jint JNICALL
Java_com_example_catlight_core_CatLightBridge_originalPresetCount(JNIEnv *env, jobject thiz) {
    (void)env; (void)thiz;
    return cl_original_preset_count();
}

JNIEXPORT jintArray JNICALL
Java_com_example_catlight_core_CatLightBridge_originalPresetRgb(JNIEnv *env, jobject thiz, jint index) {
    (void)thiz;
    uint8_t rgb[3] = {0, 0, 0};
    if (cl_original_preset_at(index, rgb, NULL, 0) != 0) {
        return NULL;
    }
    jintArray out = (*env)->NewIntArray(env, 3);
    if (out == NULL) return NULL;
    jint vals[3] = {rgb[0], rgb[1], rgb[2]};
    (*env)->SetIntArrayRegion(env, out, 0, 3, vals);
    return out;
}

JNIEXPORT jboolean JNICALL
Java_com_example_catlight_core_CatLightBridge_isDarkColor(JNIEnv *env, jobject thiz, jint rgb) {
    (void)env; (void)thiz;
    return cl_is_dark_color((uint32_t)rgb) != 0 ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jbyteArray JNICALL
Java_com_example_catlight_core_CatLightBridge_renderColumn(
        JNIEnv *env, jobject thiz, jint mode_code, jfloat split_ratio,
        jint top_rgb, jint bottom_rgb, jint brightness, jint height) {
    (void)thiz;
    if (height <= 0) return NULL;
    size_t len = (size_t)height * 3;
    uint8_t *buf = (uint8_t *)malloc(len);
    if (buf == NULL) return NULL;
    int32_t rc = cl_render_column(mode_code, split_ratio,
                                  (uint32_t)top_rgb, (uint32_t)bottom_rgb,
                                  (uint8_t)brightness, height, buf);
    if (rc != 0) {
        free(buf);
        return NULL;
    }
    jbyteArray out = (*env)->NewByteArray(env, (jsize)len);
    if (out == NULL) {
        free(buf);
        return NULL;
    }
    (*env)->SetByteArrayRegion(env, out, 0, (jsize)len, (const jbyte *)buf);
    free(buf);
    return out;
}

JNIEXPORT jfloat JNICALL
Java_com_example_catlight_core_CatLightBridge_windowBrightness(
        JNIEnv *env, jobject thiz, jint brightness_slider, jboolean follow_system) {
    (void)env; (void)thiz;
    return cl_window_brightness((uint8_t)brightness_slider, follow_system ? 1 : 0);
}

JNIEXPORT jint JNICALL
Java_com_example_catlight_core_CatLightBridge_filterCount(JNIEnv *env, jobject thiz) {
    (void)env; (void)thiz;
    return cl_filter_count();
}

JNIEXPORT jstring JNICALL
Java_com_example_catlight_core_CatLightBridge_filterNameAt(JNIEnv *env, jobject thiz, jint index) {
    (void)thiz;
    char buf[32] = {0};
    if (cl_filter_name_at(index, buf, (int32_t)sizeof(buf)) != 0) {
        return NULL;
    }
    return (*env)->NewStringUTF(env, buf);
}

JNIEXPORT jint JNICALL
Java_com_example_catlight_core_CatLightBridge_filterIndexByName(
        JNIEnv *env, jobject thiz, jstring name) {
    (void)thiz;
    if (name == NULL) return -1;
    const char *chars = (*env)->GetStringUTFChars(env, name, NULL);
    if (chars == NULL) return -1;
    jint idx = cl_filter_index_by_name(chars);
    (*env)->ReleaseStringUTFChars(env, name, chars);
    return idx;
}

JNIEXPORT jint JNICALL
Java_com_example_catlight_core_CatLightBridge_ratioHeight(
        JNIEnv *env, jobject thiz, jint code, jint width, jint screen_width, jint screen_height) {
    (void)env; (void)thiz;
    return (jint)cl_ratio_height(code, (uint32_t)width,
                                 (uint32_t)screen_width, (uint32_t)screen_height);
}

JNIEXPORT jint JNICALL
Java_com_example_catlight_core_CatLightBridge_nextDelayStep(
        JNIEnv *env, jobject thiz, jint current_secs) {
    (void)env; (void)thiz;
    return (jint)cl_next_delay_step((uint8_t)current_secs);
}

JNIEXPORT jlong JNICALL
Java_com_example_catlight_core_CatLightBridge_shutterNew(
        JNIEnv *env, jobject thiz, jint delay_secs, jint burst_count, jint interval_ms) {
    (void)env; (void)thiz;
    return (jlong)(intptr_t)cl_shutter_new((uint8_t)delay_secs, (uint8_t)burst_count,
                                            (uint64_t)interval_ms);
}

JNIEXPORT void JNICALL
Java_com_example_catlight_core_CatLightBridge_shutterFree(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env; (void)thiz;
    cl_shutter_free((void *)(intptr_t)handle);
}

JNIEXPORT void JNICALL
Java_com_example_catlight_core_CatLightBridge_shutterStart(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env; (void)thiz;
    cl_shutter_start((void *)(intptr_t)handle);
}

JNIEXPORT void JNICALL
Java_com_example_catlight_core_CatLightBridge_shutterCancel(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env; (void)thiz;
    cl_shutter_cancel((void *)(intptr_t)handle);
}

JNIEXPORT jint JNICALL
Java_com_example_catlight_core_CatLightBridge_shutterState(JNIEnv *env, jobject thiz, jlong handle) {
    (void)env; (void)thiz;
    return cl_shutter_state((void *)(intptr_t)handle);
}

JNIEXPORT jintArray JNICALL
Java_com_example_catlight_core_CatLightBridge_shutterTick(
        JNIEnv *env, jobject thiz, jlong handle, jlong elapsed_ms, jint capacity) {
    (void)thiz;
    if (capacity <= 0) return NULL;
    uint8_t *events = (uint8_t *)malloc((size_t)capacity);
    uint8_t *indices = (uint8_t *)malloc((size_t)capacity);
    if (events == NULL || indices == NULL) {
        free(events); free(indices);
        return NULL;
    }
    int32_t n = cl_shutter_tick((void *)(intptr_t)handle, (uint64_t)elapsed_ms,
                                events, indices, capacity);
    jintArray out = NULL;
    if (n > 0) {
        out = (*env)->NewIntArray(env, n);
        if (out != NULL) {
            jint *packed = (jint *)malloc((size_t)n * sizeof(jint));
            if (packed != NULL) {
                for (int32_t i = 0; i < n; i++) {
                    packed[i] = ((jint)events[i] << 8) | (jint)indices[i];
                }
                (*env)->SetIntArrayRegion(env, out, 0, n, packed);
                free(packed);
            }
        }
    }
    free(events); free(indices);
    return out;
}
