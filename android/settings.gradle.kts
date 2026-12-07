// The engine on its own, for its release (an AAR, tools/release.sh) and for an app that builds against a
// checkout of this repo instead of a release (includeBuild, see the README). An app that takes a release
// never reads this file.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "engine"
