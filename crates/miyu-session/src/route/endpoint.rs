//! 照一家供应商拼出发请求要的几样（施工 R-5 补，从 `probe.rs` 抽出来）：地址、key、另配的头（施工 PH-1：引用的密钥在这里取）。不走路由、池、冷却：
//! `provider.test` 试一家，远程的 embedding（`embed/remote.rs`）照 `models.embedding` 点名的那一家发。配置照调的一方手里
//! 的那一份（会话里是这一轮冻结的）。

use miyu_config::secret::{Reference, Secret};
use miyu_config::{Address, Values};
use miyu_http::Endpoint;
use miyu_models::Knowledge;
use miyu_models::provider::{self, NoModel, Provider};

/// 一家供应商：它的配置、地址、key（配了的）、换好的另配的头。
pub(crate) struct Reached {
    /// 这一家照配置和模型资料合出来的样子：驱动、另配的头的模板。
    pub(crate) provider: Provider,
    /// 地址（环境变量的引用已经照核心的环境换好）。
    pub(crate) base_url: String,
    /// key：配了的；不带认证的本机服务没有。
    pub(crate) key: Option<Secret>,
    /// 另配的头，照种子换好、引用的密钥取好（施工 PH-1）：只挂到端点上，不打印。用到 `{model}` 这几格的不在里面（施工 PH-3）。
    pub(crate) headers: Vec<(String, String)>,
}

impl Reached {
    /// 发请求的端点：地址、key、另配的头。
    pub(crate) fn endpoint(&self) -> Endpoint {
        let endpoint = match &self.key {
            Some(key) => Endpoint::new(self.base_url.clone(), key.expose()),
            None => Endpoint::keyless(self.base_url.clone()),
        };
        self.headers
            .iter()
            .fold(endpoint, |endpoint, (name, value)| {
                endpoint.with_header(name, value)
            })
    }
}

/// 推不出来：英文的一句（`no provider "x"` 这样，和路由说的一样），是引用取不到的另带缺的那一样（施工 8-11 五补：试一家时
/// 给人看的话照它说）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unreached {
    /// 英文的一句。
    pub why: NoModel,
    /// 引用取不到的：哪一项、缺的是什么。
    pub missing: Option<Missing>,
}

/// 配置里引用了、却取不到的一样：哪一项（`providers.<编号>.key` 这样的键）、引用的什么。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    /// 写着引用的那一项。
    pub key: String,
    /// 引用的密钥、环境变量。
    pub reference: Reference,
}

impl From<NoModel> for Unreached {
    fn from(why: NoModel) -> Unreached {
        Unreached { why, missing: None }
    }
}

/// 照配置 `values`、模型资料 `knowledge` 找编号是 `id` 的那一家，地址、key、另配的头引用的密钥照 `secret` 取，头照种子 `seed`
/// 换（一次性的是用途，试一家的是固定的那一个）。
///
/// # Errors
///
/// 没配这一家；地址取不到；配了 key 却取不到；另配的头引用的密钥、环境变量取不到（后三种带上缺的那一样）。
pub(crate) fn reach(
    values: &Values,
    knowledge: &Knowledge<'_>,
    id: &str,
    seed: &str,
    secret: &dyn Fn(&Reference) -> Option<Secret>,
) -> Result<Reached, Unreached> {
    let provider = provider::provider(values, knowledge, id)?;
    let base_url = provider::resolve_base_url(&provider, secret).map_err(|why| Unreached {
        why,
        missing: match &provider.base_url {
            Address::Env(name) => Some(Missing {
                key: format!("providers.{id}.base_url"),
                reference: Reference::Env(name.clone()),
            }),
            Address::Literal(_) => None,
        },
    })?;
    let key = match &provider.key {
        None => None,
        Some(reference) => Some(secret(reference).ok_or_else(|| Unreached {
            why: NoModel(format!("provider {id:?} has no usable key")),
            missing: Some(Missing {
                key: format!("providers.{id}.key"),
                reference: reference.clone(),
            }),
        })?),
    };
    let headers = provider
        .headers(seed, secret)
        .map_err(|unfilled| Unreached {
            missing: Some(Missing {
                key: format!("providers.{id}.headers"),
                reference: unfilled.reference.clone(),
            }),
            why: NoModel::from(unfilled),
        })?
        // 这里发的不是会话的模型请求：用到 `{model}` 这几格的头不发（施工 PH-3）。
        .plain;
    Ok(Reached {
        provider,
        base_url,
        key,
        headers,
    })
}
