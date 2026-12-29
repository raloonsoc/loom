package loom.wear

import android.content.Context

fun phone(context: Context): Phone = RealPhone(context)
