use super::*;

// ---------- 3) مزوّد محفظة: حقن EIP-1193 حقيقي، مفاتيح خارج الصفحة ----------

/// تصنيف طريقة JSON-RPC محفظة قبل أي عرض/تنفيذ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalletMethodClass {
    /// قراءة عامة بلا حساب ولا توقيع.
    ReadOnly,
    /// حساب/توقيع/معاملة/إعداد: موافقة مستخدم صريحة.
    NeedsApproval,
    /// خطرة بذاتها (`eth_sign` يوقّع بلا سياق): رفض دائم.
    Forbidden,
    /// غير معروفة: رفض افتراضي، لا تمرير أعمى لمزوّد.
    Unknown,
}

pub fn classify_wallet_method(method: &str) -> WalletMethodClass {
    match method {
        "eth_chainId"
        | "net_version"
        | "eth_blockNumber"
        | "eth_gasPrice"
        | "eth_maxPriorityFeePerGas"
        | "eth_getBalance"
        | "eth_getCode"
        | "eth_getTransactionCount"
        | "eth_getTransactionByHash"
        | "eth_getTransactionReceipt"
        | "eth_call"
        | "eth_estimateGas"
        | "eth_feeHistory"
        | "eth_getBlockByNumber"
        | "eth_getBlockByHash"
        | "eth_getLogs"
        | "web3_clientVersion"
        | "wallet_getCapabilities" => WalletMethodClass::ReadOnly,
        // eth_accounts يكشف حسابًا موصولًا: موافقة، لا قراءة حرة.
        "eth_accounts"
        | "eth_requestAccounts"
        | "wallet_requestPermissions"
        | "wallet_getPermissions"
        | "wallet_revokePermissions"
        | "personal_sign"
        | "eth_signTypedData"
        | "eth_signTypedData_v3"
        | "eth_signTypedData_v4"
        | "eth_sendTransaction"
        | "eth_sendRawTransaction"
        | "wallet_switchEthereumChain"
        | "wallet_addEthereumChain"
        | "wallet_watchAsset"
        | "wallet_sendCalls"
        | "wallet_getCallsStatus" => WalletMethodClass::NeedsApproval,
        "eth_sign" | "eth_signTransaction" | "personal_ecRecover" => WalletMethodClass::Forbidden,
        _ => WalletMethodClass::Unknown,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletRequestVerdict {
    pub class: WalletMethodClass,
    pub gate: CapabilityGate,
    pub reason: &'static str,
}

pub(crate) const WALLET_MAX_PARAMS_BYTES: usize = 64 * 1024;

/// تحقق طلب محفظة وصل المضيف من الصفحة: أصل آمن
/// (https أو localhost)، طريقة مصنفة، وparams
/// JSON صالحة محدودة الحجم بصيغة EIP-1193
/// (مصفوفة/كائن/غياب). لا تنفيذ هنا ولا مفتاح.
pub fn validate_wallet_request(
    origin: &str,
    method: &str,
    params_json: Option<&str>,
) -> WalletRequestVerdict {
    let blocked = |class, reason| WalletRequestVerdict {
        class,
        gate: CapabilityGate::BlockedByDecision,
        reason,
    };
    let class = classify_wallet_method(method);
    if !secure_origin(origin) {
        return blocked(class, "wallet-origin-not-secure");
    }
    match class {
        WalletMethodClass::Forbidden => return blocked(class, "wallet-method-forbidden"),
        WalletMethodClass::Unknown => return blocked(class, "wallet-method-unknown"),
        _ => {}
    }
    if let Some(params) = params_json {
        if params.len() > WALLET_MAX_PARAMS_BYTES {
            return blocked(class, "wallet-params-oversize");
        }
        match serde_json::from_str::<serde_json::Value>(params) {
            Ok(serde_json::Value::Array(_))
            | Ok(serde_json::Value::Object(_))
            | Ok(serde_json::Value::Null) => {}
            _ => return blocked(class, "wallet-params-invalid"),
        }
    }
    WalletRequestVerdict {
        class,
        // الحسم/التوقيع عند سطح محفظة المضيف بعد
        // موافقة المستخدم؛ الصفحة لا ترى مفتاحًا.
        gate: CapabilityGate::PendingHost,
        reason: match class {
            WalletMethodClass::ReadOnly => "wallet-read-only-pending-host",
            _ => "wallet-needs-user-approval",
        },
    }
}

/// أصل آمن لحقن محفظة/DRM: أصل مُسلسَل صارم
/// (`scheme://host[:port]` وشرطة أخيرة اختيارية
/// وحدها) — لا مسار ولا استعلام ولا اعتماد ولا
/// منفذ فاسد (كانت كلها تُقبل قبل مراجعة TEAM10).
/// https لأي مضيف صالح، وhttp لـloopback فقط
/// (`localhost`/`127.0.0.0/8`/`::1`).
pub fn secure_origin(origin: &str) -> bool {
    let Some((scheme, rest)) = origin.split_once("://") else {
        return false;
    };
    let scheme = scheme.to_ascii_lowercase();
    if scheme != "https" && scheme != "http" {
        return false;
    }
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.is_empty()
        || authority.contains(['/', '?', '#', '@', '\\'])
        || authority
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return false;
    }
    let Some(host) = host_of_url(&format!("{scheme}://{authority}")) else {
        return false;
    };
    if scheme == "https" {
        return true;
    }
    host == "localhost"
        || host == "::1"
        || host
            .parse::<std::net::Ipv4Addr>()
            .map(|ip| ip.is_loopback())
            .unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalletProviderPlan {
    pub injection_js: String,
    /// الحقن نفسه عند مضيف CEF (`PendingHost`)؛
    /// السكربت جاهز ومختبر هنا، ولا ادعاء أنه حُقن.
    pub gate: CapabilityGate,
}

pub(crate) fn valid_chain_id_hex(chain_id: &str) -> bool {
    chain_id.len() >= 3
        && chain_id.len() <= 18
        && chain_id.starts_with("0x")
        && chain_id[2..].bytes().all(|b| b.is_ascii_hexdigit())
        && !chain_id[2..].starts_with('0')
}

pub(crate) fn valid_uuid(text: &str) -> bool {
    text.len() == 36
        && text.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}

/// أيقونة EIP-6963 بهوية ONYX (مربع أسود وحرف O
/// أبيض وصاعقة صفراء) كـSVG data URI مرسوم عندنا؛
/// EIP-6963 يشترط أيقونة، والفارغة تُرفض عند dapps.
pub const WALLET_ICON_DATA_URI: &str = "data:image/svg+xml,%3Csvg%20xmlns=%27http://www.w3.org/2000/svg%27%20viewBox=%270%200%2064%2064%27%3E%3Crect%20width=%2764%27%20height=%2764%27%20rx=%2712%27%20fill=%27%23000%27/%3E%3Ccircle%20cx=%2732%27%20cy=%2734%27%20r=%2716%27%20fill=%27none%27%20stroke=%27%23fff%27%20stroke-width=%277%27/%3E%3Cpath%20d=%27M36%204%20L24%2022%20h8%20L28%2034%20L44%2014%20h-9%20z%27%20fill=%27%23ffcc00%27/%3E%3C/svg%3E";

/// سكربت حقن مزوّد `window.ethereum` (EIP-1193 +
/// إعلان EIP-6963 بهويتنا). ضمانات مدمجة:
/// - مزوّد قائم لا يُدهس ولا يُلفّ: `window.ethereum`
///   يبقى له، وإعلان EIP-6963 عندنا يخرج على أي حال
///   (اكتشاف متعدد المحافظ هو غرض 6963 أصلًا).
/// - لا حساب مكشوف ابتداءً (`selectedAddress=null`)،
///   ولا مفتاح/بذرة في الصفحة إطلاقًا، ولا انتحال
///   MetaMask (`isMetaMask:false` صراحة).
/// - `request` يعلّق وعدًا وينادي المضيف عبر
///   console بمعرّف وطريقة فقط — params لا تغادر
///   الصفحة ولا تدخل سجل console، والمضيف لا يوقّع
///   ولا ينفّذ بناءً على params قابلة للعبث بها من
///   الصفحة (حد ثقة القناة في `host_gates`).
/// - الرد بسكربت [`wallet_response_js`] وحده.
pub fn wallet_provider_plan(
    origin: &str,
    chain_id_hex: &str,
    announce_uuid: &str,
) -> Option<WalletProviderPlan> {
    if !secure_origin(origin) || !valid_chain_id_hex(chain_id_hex) || !valid_uuid(announce_uuid) {
        return None;
    }
    // chain_id/uuid مُتحقق منهما حرفيًا أعلاه، فالتضمين آمن.
    let injection_js = format!(
        r#";(function(){{try{{
 if(window.__onyxWalletProvider)return;
 var pending=new Map();var listeners={{}};var nextId=1;
 var provider={{
  isOnyxRust:true,isMetaMask:false,chainId:'{chain_id_hex}',
  networkVersion:String(parseInt('{chain_id_hex}',16)),
  selectedAddress:null,
  isConnected:function(){{return true;}},
  request:function(args){{
   if(!args||typeof args.method!=='string'||!args.method||args.method.length>64)
     return Promise.reject({{code:-32602,message:'invalid request'}});
   var id=nextId++;
   return new Promise(function(resolve,reject){{
    pending.set(id,{{resolve:resolve,reject:reject,method:args.method}});
    try{{console.log('ONYX_WALLET_REQUEST\t'+id+'\t'+args.method);}}catch(e){{}}
   }});
  }},
  on:function(event,handler){{
   if(typeof handler!=='function')return provider;
   (listeners[event]=listeners[event]||[]).push(handler);return provider;}},
  removeListener:function(event,handler){{
   var list=listeners[event]||[];var i=list.indexOf(handler);
   if(i>=0)list.splice(i,1);return provider;}},
  enable:function(){{return provider.request({{method:'eth_requestAccounts'}});}}
 }};
 window.__onyxWalletPending=pending;
 window.__onyxWalletResolve=function(id,payload){{
  var entry=pending.get(id);if(!entry)return false;pending.delete(id);
  if(payload&&payload.__onyxError)entry.reject(payload.__onyxError);
  else entry.resolve(payload);return true;}};
 window.__onyxWalletEmit=function(event,data){{
  if(event==='chainChanged'&&typeof data==='string'){{provider.chainId=data;
   provider.networkVersion=String(parseInt(data,16));}}
  if(event==='accountsChanged')provider.selectedAddress=
   (Array.isArray(data)&&data.length)?data[0]:null;
  (listeners[event]||[]).slice().forEach(function(h){{try{{h(data);}}catch(e){{}}}});}};
 if(window.ethereum){{window.__onyxProviderSkipped=1;}}
 else{{
  try{{Object.defineProperty(window,'ethereum',{{value:provider,writable:false,configurable:true}});}}
  catch(e){{window.ethereum=provider;}}
 }}
 window.__onyxWalletProvider=provider;
 var info={{uuid:'{announce_uuid}',name:'ONYX RUST Wallet',
  icon:'{WALLET_ICON_DATA_URI}',rdns:'rust.onyx.wallet'}};
 var announce=function(){{try{{window.dispatchEvent(
   new CustomEvent('eip6963:announceProvider',{{detail:Object.freeze({{info:info,provider:provider}})}}));
  }}catch(e){{}}}};
 try{{window.addEventListener('eip6963:requestProvider',announce);}}catch(e){{}}
 announce();
}}catch(e){{}}}})();
"#
    );
    Some(WalletProviderPlan {
        injection_js,
        gate: CapabilityGate::PendingHost,
    })
}

pub(crate) fn escape_js_json(json: &str) -> String {
    // منع كسر وسم script وفواصل JS الخطرة داخل JSON المضمّن.
    json.replace("</", "<\\/")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// سكربت رد المضيف على طلب معلّق: نتيجة JSON
/// مُتحقق منها، أو خطأ EIP-1193 برمز/رسالة.
pub fn wallet_response_js(request_id: u64, result_json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(result_json).ok()?;
    let canonical = serde_json::to_string(&value).ok()?;
    Some(format!(
        "window.__onyxWalletResolve&&window.__onyxWalletResolve({request_id},{});",
        escape_js_json(&canonical)
    ))
}

pub fn wallet_error_js(request_id: u64, code: i32, message: &str) -> String {
    let payload = serde_json::json!({"__onyxError": {"code": code, "message": message}});
    format!(
        "window.__onyxWalletResolve&&window.__onyxWalletResolve({request_id},{});",
        escape_js_json(&payload.to_string())
    )
}
