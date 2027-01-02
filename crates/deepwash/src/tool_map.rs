use deepwash_core::model::Tool;

#[derive(Debug)]
pub struct ToolMap<Value> {
    clean: Value,
    docker: Value,
    purge: Value,
    installer: Value,
    analyze: Value,
    uninstall: Value,
}

impl<Value> ToolMap<Value> {
    pub fn build(mut make: impl FnMut(Tool) -> Value) -> Self {
        Self {
            clean: make(Tool::Clean),
            docker: make(Tool::Docker),
            purge: make(Tool::Purge),
            installer: make(Tool::Installer),
            analyze: make(Tool::Analyze),
            uninstall: make(Tool::Uninstall),
        }
    }

    pub fn of(&self, tool: Tool) -> &Value {
        match tool {
            Tool::Clean => &self.clean,
            Tool::Docker => &self.docker,
            Tool::Purge => &self.purge,
            Tool::Installer => &self.installer,
            Tool::Analyze => &self.analyze,
            Tool::Uninstall => &self.uninstall,
        }
    }

    pub fn of_mut(&mut self, tool: Tool) -> &mut Value {
        match tool {
            Tool::Clean => &mut self.clean,
            Tool::Docker => &mut self.docker,
            Tool::Purge => &mut self.purge,
            Tool::Installer => &mut self.installer,
            Tool::Analyze => &mut self.analyze,
            Tool::Uninstall => &mut self.uninstall,
        }
    }
}

#[cfg(test)]
mod tests;
