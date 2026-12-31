use super::*;

impl F {
    pub fn request<'a>(&self, locations: &'a str, endpoint: &'a str) -> Registration<'a> {
        Registration {
            token: None,
            capability: None,
            locations,
            events: None,
            endpoint,
            keys: self.keys(),
        }
    }

    pub fn send(
        &mut self,
        request: Registration<'_>,
        cfg: &PushConfig,
    ) -> Result<SubscribeResult, PushError> {
        self.push
            .subscribe(&mut self.grants, request, &mut self.r, cfg)
    }

    pub fn add(
        &mut self,
        scope: &str,
        endpoint: &str,
        events: Option<Vec<String>>,
        cfg: &PushConfig,
    ) -> Result<SubscribeResult, PushError> {
        let token = self.token.clone();
        let mut request = self.request(scope, endpoint);
        request.token = Some(&token);
        request.events = events;
        self.send(request, cfg)
    }
}
