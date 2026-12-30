package io.github.kerxs.xxtplus

import android.annotation.SuppressLint
import android.app.Activity
import android.os.Bundle
import android.webkit.WebView
import android.webkit.WebViewClient

/** Debug builds only: shows the URL in the intent's "url" extra in a WebView, for ScreenReadTest (屏幕读题). */
class ExamPageActivity : Activity() {
    @Volatile var loaded = false

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val web = WebView(this)
        web.settings.javaScriptEnabled = true
        web.settings.domStorageEnabled = true
        web.webViewClient = object : WebViewClient() {
            override fun onPageFinished(view: WebView?, url: String?) { loaded = true }
        }
        setContentView(web)
        web.loadUrl(intent.getStringExtra("url") ?: "about:blank")
    }
}
