import java.util.Properties

plugins {
    id("com.android.application")
}

// The browser's version is the workspace's, and the store's its crate's, so
// there is one place to bump each.
fun versionIn(manifest: String): String = rootProject.file(manifest).readLines()
    .first { it.startsWith("version = ") }
    .substringAfter('"').substringBefore('"')

val browserVersion = versionIn("../Cargo.toml")
val storeVersion = versionIn("../crates/bek-store/Cargo.toml")

// A version code that only grows: MM mmm ppp.
fun versionCodeOf(version: String): Int {
    val (major, minor, patch) = version.substringBefore('-').split('.').map { it.toInt() }
    require(major <= 20 && minor < 1000 && patch < 1000) { "versionCode: $version does not fit" }
    return major * 1_000_000 + minor * 1_000 + patch
}

android {
    namespace = "io.github.bek_family.browser"
    compileSdk = 36
    // The NDK `cargo xtask apk` built with, so that Gradle strips the
    // library it packages; its version read from the NDK itself.
    providers.environmentVariable("ANDROID_NDK_HOME").orNull?.let { path ->
        ndkPath = path
        file("$path/source.properties").readLines()
            .firstOrNull { it.startsWith("Pkg.Revision") }
            ?.substringAfter("=")?.trim()
            ?.let { ndkVersion = it }
    }

    defaultConfig {
        minSdk = 28
        targetSdk = 36
        ndk {
            abiFilters += "arm64-v8a"
        }
    }

    // Two programs of one code, told apart by their package: the native
    // side begins on the browser or on the store by its name.
    flavorDimensions += "program"
    productFlavors {
        create("browser") {
            applicationId = "io.github.bek_family.browser"
            versionCode = versionCodeOf(browserVersion)
            versionName = browserVersion
            manifestPlaceholders["label"] = "bek-browser"
        }
        create("store") {
            applicationId = "io.github.bek_family.store"
            versionCode = versionCodeOf(storeVersion)
            versionName = storeVersion
            manifestPlaceholders["label"] = "Bek Store"
        }
    }

    // bek-family's key, kept apart from the code: the file BEK_ANDROID_KEY
    // names says where it is (`cargo xtask apk --release`). With none, a
    // release is left unsigned.
    val releaseKey = providers.environmentVariable("BEK_ANDROID_KEY").orNull?.let { path ->
        val key = Properties().apply { file(path).inputStream().use { load(it) } }
        signingConfigs.create("bekFamily") {
            storeFile = file(path).resolveSibling(key.getProperty("storeFile"))
            storePassword = key.getProperty("storePassword")
            keyAlias = key.getProperty("keyAlias")
            keyPassword = key.getProperty("storePassword")
            enableV3Signing = true
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = releaseKey
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

dependencies {
    // The activity the native library runs behind: GameActivity, whose
    // input connection hands over the phone's own keyboard's text. The
    // version android-activity 0.6 is written against; its C glue is
    // android-activity's own.
    implementation("androidx.games:games-activity:4.4.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    // Those pull two Kotlin standard libraries holding the same classes;
    // the BOM makes them one.
    implementation(platform("org.jetbrains.kotlin:kotlin-bom:1.8.22"))
}
