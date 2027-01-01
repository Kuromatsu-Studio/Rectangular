use std::collections::{HashMap, HashSet};

use crate::{
    diagnostics::{CompilerError, Diag},
    type_checker::{
        attrs::Attr,
        types::{StructId, StructInfo, Type, TypeId},
    },
};

struct MachineTarget {
    pointer_size: usize,
}

#[derive(Debug, Clone)]
struct Layout {
    size: usize,  //In bytes
    align: usize, //In bytes
    offsets: Vec<usize>,
}

type LayoutResult = Result<Layout, String>;

struct LayoutCalc<'a> {
    types: &'a [Type],
    target: MachineTarget,
    struct_infos: &'a [StructInfo],
    in_progress: HashSet<TypeId>,
    cache: HashMap<TypeId, Layout>,
}

impl<'a> LayoutCalc<'a> {
    pub fn new(types: &'a [Type], struct_infos: &'a [StructInfo]) -> Self {
        LayoutCalc {
            types,
            target: MachineTarget { pointer_size: 8 }, //Just hardcoded to 8 bytes for now
            struct_infos,
            in_progress: HashSet::new(),
            cache: HashMap::new(),
        }
    }

    fn layout_of(&mut self, ty_id: TypeId) -> LayoutResult {
        if let Some(layout) = self.cache.get(&ty_id) {
            return Ok(layout.clone());
        }

        if !self.in_progress.insert(ty_id) {
            return Err("Cyclic type layout detected".to_string());
        }

        let offsets = Vec::new();
        let res: LayoutResult = match &self.types[ty_id.0] {
            Type::TYPE => Err("Type `type` has no runtime layout".to_string()),
            Type::Error => Err("The <error> type has no layout".to_string()),
            Type::Noreturn | Type::U0 => Ok(Layout {
                size: 0,
                align: 1,
                offsets,
            }),
            Type::Bool | Type::C8 | Type::U8 | Type::I8 => Ok(Layout {
                size: 1,
                align: 1,
                offsets,
            }),
            Type::C16 | Type::U16 | Type::I16 => Ok(Layout {
                size: 2,
                align: 2,
                offsets,
            }),
            Type::F32 | Type::C32 | Type::U32 | Type::I32 => Ok(Layout {
                size: 4,
                align: 4,
                offsets,
            }),
            Type::F64 | Type::U64 | Type::I64 => Ok(Layout {
                size: 8,
                align: 8,
                offsets,
            }),
            Type::USIZE | Type::ISIZE | Type::Lambda { .. } | Type::Pointer(_) => Ok(Layout {
                size: self.target.pointer_size,
                align: self.target.pointer_size,
                offsets,
            }),
            Type::Struct(id) => self.layout_of_struct(*id),
        };

        // Always clear in_progress so non-cyclic future queries aren't poisoned.
        self.in_progress.remove(&ty_id);

        let layout = res?;
        self.cache.insert(ty_id, layout.clone());
        Ok(layout)
    }

    fn layout_of_struct(&mut self, id: StructId) -> LayoutResult {
        let info = &self.struct_infos[id.0];
        let packed = info.attrs.iter().any(|(a, _)| matches!(a, Attr::Packed));

        let mut size: usize = 0;
        let mut align = 1;
        let mut offsets = Vec::new();

        for (_, ty) in &info.members {
            let field = self.layout_of(*ty)?;

            let field_align = if packed { 1 } else { field.align };

            size = size.next_multiple_of(field_align);
            offsets.push(size);
            size += field.size;
            align = align.max(field_align);
        }

        Ok(Layout {
            size: size.next_multiple_of(align),
            align,
            offsets,
        })
    }
}
