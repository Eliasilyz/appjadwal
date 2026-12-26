# Keep UniFFI / JNA bindings
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { *; }
-keep class com.cadence.habits.core.** { *; }
-dontwarn java.awt.**
