// The Android app's Gradle side: it only packages. The code is the Rust
// library `crates/android`, which `cargo xtask apk` builds into
// app/src/main/jniLibs before Gradle is called, and one Java class.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "bek-browser"

include(":app")
