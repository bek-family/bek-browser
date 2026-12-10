plugins {
    id("com.android.application")
}

// The browser's version is the workspace's, so there is one place to bump it.
val browserVersion = rootProject.file("../Cargo.toml").readLines()
    .first { it.startsWith("version = ") }
    .substringAfter('"').substringBefore('"')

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
        applicationId = "io.github.bek_family.browser"
        minSdk = 28
        targetSdk = 36
        versionCode = versionCodeOf(browserVersion)
        versionName = browserVersion
        ndk {
            abiFilters += "arm64-v8a"
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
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
