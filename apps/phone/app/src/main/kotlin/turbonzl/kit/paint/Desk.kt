// What the shared painter's files need of each other. It has the names of the engine's own (compose-kit, paint/Desk.kt) and goes when that is copied here.
package turbonzl.kit.paint

import androidx.compose.runtime.Stable
import androidx.compose.runtime.staticCompositionLocalOf
import org.json.JSONArray
import org.json.JSONObject

/** `icon`: the app's picture for a name of its list, or null. */
@Stable
class Kitchen(val icon: (String) -> Int?)
val LocalKitchen = staticCompositionLocalOf<Kitchen> { error("the painter needs a Kitchen") }

@Stable
class Desk(private val send: (act: JSONObject, value: Any?) -> Unit) { fun use(act: JSONObject, value: Any? = null) = send(act, value) }

internal fun JSONObject.text(key: String): String = if (isNull(key)) "" else optString(key)
internal fun JSONObject.act(key: String = "act"): JSONObject? = optJSONObject(key)
internal fun JSONArray?.objects(): List<JSONObject> = this?.let { a -> List(a.length()) { a.getJSONObject(it) } }.orEmpty()
