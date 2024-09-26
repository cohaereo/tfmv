use std::{fs::File, io::Read, path::Path};

use anyhow::{ensure, Context};
use log::{info, warn};

pub struct ShaderCompiler {
    compiler: shaderc::Compiler,
}

fn resolve_include(
    requested_file: &str,
    rtype: shaderc::IncludeType,
    _source_file: &str,
    _depth: usize,
) -> shaderc::IncludeCallbackResult {
    info!(path = requested_file; "Importing file");
    if rtype == shaderc::IncludeType::Relative {
        warn!(path = requested_file; "Relative imports are not supported (yet)");
    }

    let p = Path::new("assets/shaders/").join(requested_file);
    let mut f = File::open(p).map_err(|e| e.to_string())?;
    let mut inc_source = String::new();
    f.read_to_string(&mut inc_source)
        .map_err(|e| e.to_string())?;
    Ok(shaderc::ResolvedInclude {
        resolved_name: "src/shaders/".to_string() + requested_file,
        content: inc_source,
    })
}

impl ShaderCompiler {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            compiler: shaderc::Compiler::new().context("Failed to create shaderc instance")?,
        })
    }

    pub fn compile<S: AsRef<str>>(
        &self,
        source: &str,
        name: S,
        kind: ShaderType,
    ) -> anyhow::Result<Vec<u32>> {
        let mut options = shaderc::CompileOptions::new().unwrap();
        options.set_source_language(shaderc::SourceLanguage::HLSL);
        options.set_include_callback(resolve_include);

        let blob = self.compiler.compile_into_spirv(
            source,
            shaderc::ShaderKind::Vertex,
            name.as_ref(),
            kind.entrypoint(),
            Some(&options),
        )?;

        Ok(blob.as_binary().to_vec())
    }
}

#[derive(Clone, Copy)]
pub enum ShaderType {
    Vertex,
    Pixel,
    Compute,
    Geometry,
    // TessControl,
    // TessEvaluation,
}

impl ShaderType {
    fn entrypoint(&self) -> &str {
        match self {
            ShaderType::Vertex => "vertex",
            ShaderType::Pixel => "pixel",
            ShaderType::Compute => "compute",
            ShaderType::Geometry => "geometry",
            // ShaderType::TessControl => "tess_control",
            // ShaderType::TessEvaluation => "tess_evaluation",
        }
    }
}

impl From<ShaderType> for shaderc::ShaderKind {
    fn from(val: ShaderType) -> Self {
        match val {
            ShaderType::Vertex => shaderc::ShaderKind::Vertex,
            ShaderType::Pixel => shaderc::ShaderKind::Fragment,
            ShaderType::Compute => shaderc::ShaderKind::Compute,
            ShaderType::Geometry => shaderc::ShaderKind::Geometry,
            // ShaderType::TessControl => shaderc::ShaderKind::TessControl,
            // ShaderType::TessEvaluation => shaderc::ShaderKind::TessEvaluation,
        }
    }
}
